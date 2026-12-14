//! Experimental per-file key schedule for the v2 draft.
use super::{Chunk, GLOBAL, Header, LOCAL, invalid, seal};
use aes_gcm::Aes256Gcm;
use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce, Tag, aead::AeadInPlace};
use secrecy::{ExposeSecret, ExposeSecretMut, SecretBox, SecretSlice};
use std::io::{self, Read, Write};
use zeroize::Zeroizing;

use chacha20poly1305::aead::consts::{U0, U12, U16};
type Cipher = dyn AeadInPlace<NonceSize = U12, TagSize = U16, CiphertextOverhead = U0>;

pub mod ecc;
pub mod messages;

const VERSION: u8 = 0x87;
const TAG: usize = 16;
const MEMORY: u32 = 65536;
pub const MAX_PASSPHRASE: usize = 4096;
pub const MAX_PLAINTEXT: u64 = 1 << 30;
pub const MAX_STORED: u64 = MAX_PLAINTEXT + (16 << 20);

fn check_length(header: Header, compressed: bool) -> io::Result<()> {
    let max = if compressed {
        MAX_STORED
    } else {
        MAX_PLAINTEXT
    };
    if header.length > max {
        return Err(invalid("encrypted profile length exceeds limit"));
    }
    Ok(())
}

#[derive(Clone, Copy, Default)]
#[repr(u8)]
pub enum Suite {
    #[default]
    ChaCha20Poly1305 = 1,
    Aes256Gcm = 2,
}

pub enum Credential {
    Raw(SecretBox<[u8; 32]>),
    Passphrase(SecretSlice<u8>),
}

fn auth() -> io::Error {
    invalid("authentication failed")
}

impl Credential {
    /// Read exactly 32 binary bytes, with no newline handling.
    pub fn read_key(mut src: impl Read) -> io::Result<Self> {
        let mut key = SecretBox::<[u8; 32]>::default();
        src.read_exact(key.expose_secret_mut())?;
        super::eof(src)?;
        Ok(Self::Raw(key))
    }

    fn kdf(&self) -> u8 {
        u8::from(matches!(self, Self::Passphrase(_)))
    }

    /// Keep the caller's original buffer guarded until this copy completes.
    pub fn from_passphrase(bytes: &[u8]) -> io::Result<Self> {
        if !(1..=MAX_PASSPHRASE).contains(&bytes.len()) {
            return Err(invalid("invalid passphrase length"));
        }
        let mut secret: SecretSlice<u8> = vec![0; bytes.len()].into();
        secret.expose_secret_mut().copy_from_slice(bytes);
        Ok(Self::Passphrase(secret))
    }

    fn extract(&self, salt: &[u8; 28]) -> io::Result<hkdf::Hkdf<sha2::Sha256>> {
        let extract = |bytes: &[u8]| hkdf::Hkdf::new(Some(salt), bytes);
        match self {
            Self::Raw(key) => Ok(extract(key.expose_secret())),
            Self::Passphrase(secret) => {
                if !(1..=MAX_PASSPHRASE).contains(&secret.expose_secret().len()) {
                    return Err(invalid("invalid passphrase length"));
                }
                let params = Params::new(MEMORY, 3, 1, Some(32)).map_err(|_| auth())?;
                let mut blocks = Zeroizing::new(Vec::new());
                blocks
                    .try_reserve_exact(params.block_count())
                    .map_err(|_| io::ErrorKind::OutOfMemory)?;
                blocks.resize_with(params.block_count(), Block::default);
                let mut master = SecretBox::<[u8; 32]>::default();
                Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
                    .hash_password_into_with_memory(
                        secret.expose_secret(),
                        &salt[..16],
                        master.expose_secret_mut(),
                        &mut blocks[..],
                    )
                    .map_err(|_| auth())?;
                Ok(extract(master.expose_secret()))
            }
        }
    }
}

struct Profile {
    header: Header,
    global: [u8; GLOBAL],
    suite: Suite,
}

impl Profile {
    fn new(header: Header, suite: Suite, kdf: u8, random: [u8; 28]) -> Self {
        let mut global = header.bytes();
        global[4..8].copy_from_slice(&[VERSION, 1, suite as u8, kdf]);
        global[12..16].copy_from_slice(&header.count.max(1).to_le_bytes());
        global[32..60].copy_from_slice(&random);
        seal(&mut global);
        Self {
            header,
            global,
            suite,
        }
    }

    // Extract fields only. Each profile must compare the complete canonical header.
    fn fields(g: &[u8; GLOBAL], limit: u64, kdf: u8) -> io::Result<Self> {
        let suite = match g[6] {
            1 => Suite::ChaCha20Poly1305,
            2 => Suite::Aes256Gcm,
            _ => return Err(auth()),
        };
        let mut length = [0; 8];
        let mut size = [0; 4];
        let mut random = [0; 28];
        length.copy_from_slice(&g[16..24]);
        size.copy_from_slice(&g[8..12]);
        random.copy_from_slice(&g[32..60]);
        let header = Header::new(u64::from_le_bytes(length), u32::from_le_bytes(size))
            .map_err(|_| auth())?;
        check_length(header, g[5] & 4 != 0).map_err(|_| auth())?;
        if header.length > limit {
            return Err(auth());
        }
        Ok(Self::new(header, suite, kdf, random))
    }

    fn parse(wire: &[u8], limit: u64, kdf: u8) -> io::Result<Self> {
        let g = wire
            .get(..GLOBAL)
            .ok_or_else(auth)?
            .try_into()
            .map_err(|_| auth())?;
        let p = Self::fields(g, limit, kdf)?;
        let header = p.header;
        let expected =
            GLOBAL as u64 + header.length + u64::from(header.count.max(1)) * (LOCAL + TAG) as u64;
        if &p.global != g || wire.len() as u64 != expected {
            return Err(auth());
        }
        Ok(p)
    }

    fn records(&self) -> impl Iterator<Item = Chunk> {
        self.header
            .chunks()
            .chain((self.header.count == 0).then_some(Chunk {
                index: 0,
                offset: GLOBAL as u64,
                length: 0,
            }))
    }

    fn nonce(index: u32) -> Nonce {
        let mut nonce = Nonce::default();
        nonce[..4].copy_from_slice(&index.to_le_bytes());
        nonce
    }

    fn aad(&self, c: Chunk) -> [u8; GLOBAL + LOCAL] {
        let mut aad = [0; GLOBAL + LOCAL];
        aad[..GLOBAL].copy_from_slice(&self.global);
        // Both local CRC fields are canonical zeros for AEAD (see format-v2.md).
        aad[GLOBAL..GLOBAL + 12].copy_from_slice(&c.bytes(&[])[..12]);
        aad
    }

    // Layout::apply must finalize the profile before key derivation.
    fn file_key(&self, credential: &Credential) -> io::Result<SecretBox<[u8; 32]>> {
        let hkdf = credential.extract(self.global[32..60].try_into().map_err(|_| auth())?)?;
        let mut key = SecretBox::<[u8; 32]>::default();
        hkdf.expand_multi_info(
            &[b"Shachofen/v2/file-key", &self.global[4..8]],
            key.expose_secret_mut(),
        )
        .map_err(|_| auth())?;
        Ok(key)
    }

    fn cipher(&self, credential: &Credential) -> io::Result<Box<Cipher>> {
        let key = self.file_key(credential)?;
        Ok(match self.suite {
            Suite::ChaCha20Poly1305 => Box::new(ChaCha20Poly1305::new(key.expose_secret().into())),
            Suite::Aes256Gcm => Box::new(Aes256Gcm::new(key.expose_secret().into())),
        })
    }

    fn encrypt_record(&self, cipher: &Cipher, c: Chunk, data: &mut [u8]) -> io::Result<Tag> {
        cipher
            .encrypt_in_place_detached(&Self::nonce(c.index), &self.aad(c), data)
            .map_err(|_| auth())
    }

    fn open_record(
        &self,
        cipher: &Cipher,
        c: Chunk,
        mut record: &[u8],
        data: &mut [u8],
    ) -> io::Result<()> {
        super::verify_record(&mut record, c, data).map_err(|_| auth())?;
        let mut tag = Tag::default();
        record.read_exact(&mut tag).map_err(|_| auth())?;
        if !record.is_empty() {
            return Err(auth());
        }
        cipher
            .decrypt_in_place_detached(&Self::nonce(c.index), &self.aad(c), data, &tag)
            .map_err(|_| auth())
    }

    fn write(
        &self,
        mut src: impl Read,
        mut dst: impl Write,
        credential: &Credential,
    ) -> io::Result<()> {
        let cipher = self.cipher(credential)?;
        let mut buf = Zeroizing::new(vec![0; self.header.size as usize]);
        dst.write_all(&self.global)?;
        for c in self.records() {
            let data = &mut buf[..c.length as usize];
            src.read_exact(data)?;
            let tag = self.encrypt_record(&*cipher, c, data)?;
            dst.write_all(&c.bytes(data))?;
            dst.write_all(data)?;
            dst.write_all(&tag)?;
        }
        super::eof(src)
    }
}

/// Generate fresh randomness internally. Discard the destination on any error.
pub fn encrypt(
    src: impl Read,
    dst: impl Write,
    header: Header,
    suite: Suite,
    credential: &Credential,
) -> io::Result<()> {
    check_length(header, false)?;
    let mut random = [0; 28];
    getrandom::fill(&mut random).map_err(|_| io::Error::other("randomness unavailable"))?;
    Profile::new(header, suite, credential.kdf(), random).write(src, dst, credential)
}

/// Verify every record before releasing any bytes. Requires an immutable wire image.
/// The second pass avoids retaining a whole plaintext file. Stage output for I/O failures.
pub fn decrypt(
    wire: &[u8],
    mut dst: impl Write,
    limit: u64,
    credential: &Credential,
) -> io::Result<()> {
    let p = Profile::parse(wire, limit, credential.kdf())?;
    let cipher = p.cipher(credential)?;
    let mut buf = Zeroizing::new(vec![0; p.header.size as usize]);
    for release in [false, true] {
        let mut src = &wire[GLOBAL..];
        for c in p.records() {
            let data = &mut buf[..c.length as usize];
            let (record, rest) = src
                .split_at_checked(LOCAL + data.len() + TAG)
                .ok_or_else(auth)?;
            p.open_record(&*cipher, c, record, data)?;
            src = rest;
            if release {
                dst.write_all(data)?;
            }
        }
        super::eof(src).map_err(|_| auth())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Suite::{Aes256Gcm, ChaCha20Poly1305};

    #[test]
    fn budgets_apply_before_record_allocation() {
        for (compressed, maximum) in [(false, MAX_PLAINTEXT), (true, MAX_STORED)] {
            for length in [maximum, maximum + 1] {
                let header = Header::new(length, 4096).unwrap();
                let mut g = Profile::new(header, ChaCha20Poly1305, 0, [0; 28]).global;
                if compressed {
                    g[4] = 0x89;
                    g[5] = 5;
                    seal(&mut g);
                }
                assert_eq!(Profile::fields(&g, u64::MAX, 0).is_ok(), length == maximum);
                assert!(Profile::fields(&g, maximum - 1, 0).is_err());
                if length > maximum {
                    assert!(ecc::record_lengths(&g, u64::MAX, usize::MAX).is_err());
                }
            }
        }
        assert_eq!(Header::new(MAX_STORED, 4096).unwrap().count, 266_240);
    }

    #[test]
    fn independent_vectors() {
        let mut lines = include_str!("../tests/encrypted.hex").lines();
        let raw = Credential::read_key(&(0..32).collect::<Vec<u8>>()[..]).unwrap();
        let pass = Credential::Passphrase(b"example".to_vec().into());
        for (suite, key, input) in [
            (ChaCha20Poly1305, &raw, b"".as_slice()),
            (ChaCha20Poly1305, &raw, b"example"),
            (Aes256Gcm, &raw, b"example"),
            (ChaCha20Poly1305, &pass, b"example"),
        ] {
            let h = Header::new(input.len() as u64, 4096).unwrap();
            let salt = if input.is_empty() {
                [42; 28]
            } else {
                std::array::from_fn(|i| i as u8)
            };
            let p = Profile::new(h, suite, key.kdf(), salt);
            let mut wire = Vec::new();
            p.write(input, &mut wire, key).unwrap();
            let mut hex = Vec::new();
            for byte in &wire {
                write!(hex, "{byte:02x}").unwrap();
            }
            assert_eq!(hex, lines.next().unwrap().as_bytes());
            let mut out = Vec::new();
            decrypt(&wire, &mut out, 7, key).unwrap();
            assert_eq!(out, input);
        }
        assert!(lines.next().is_none());
    }

    #[test]
    fn independent_multirecord_tags() {
        let mut lines = include_str!("../tests/multirecord.hex").lines();
        let key = Credential::read_key(&(0..32).collect::<Vec<u8>>()[..]).unwrap();
        let data = [42; 4113];
        let header = Header::new(data.len() as u64, 4096).unwrap();
        for suite in [ChaCha20Poly1305, Aes256Gcm] {
            let profile = Profile::new(header, suite, key.kdf(), [255; 28]);
            let mut wire = Vec::new();
            profile.write(&data[..], &mut wire, &key).unwrap();
            let end = GLOBAL + LOCAL + 4096 + TAG;
            let mut hex = Vec::new();
            for byte in wire[end - TAG..end].iter().chain(&wire[end + LOCAL + 17..]) {
                write!(hex, "{byte:02x}").unwrap();
            }
            assert_eq!(hex, lines.next().unwrap().as_bytes());
        }
        assert!(lines.next().is_none());
    }

    #[test]
    fn counter_and_key_domains() {
        assert_eq!(&Profile::nonce(0)[..], &[0; 12]);
        assert_eq!(
            &Profile::nonce(257)[..],
            &[1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(&Profile::nonce(u32::MAX)[..4], &[255; 4]);
        let key = Credential::read_key(&[7; 32][..]).unwrap();
        let h = Header::new(0, 4096).unwrap();
        let base = Profile::new(h, ChaCha20Poly1305, 0, [0; 28]);
        let expected = base.file_key(&key).unwrap();
        for offset in [4, 5, 6, 7, 32, 59] {
            let mut other = Profile::new(h, ChaCha20Poly1305, 0, [0; 28]);
            other.global[offset] ^= 1;
            assert_ne!(
                expected.expose_secret(),
                other.file_key(&key).unwrap().expose_secret()
            );
        }
    }

    #[test]
    fn retired_profiles_are_rejected() {
        for version in 0x83..=0x86 {
            let mut g =
                Profile::new(Header::new(0, 4096).unwrap(), ChaCha20Poly1305, 0, [0; 28]).global;
            g[4] = version;
            seal(&mut g);
            let mut wire = g.to_vec();
            wire.resize(GLOBAL + LOCAL + TAG, 0);
            assert!(Profile::parse(&wire, 0, 0).is_err());
        }
    }

    #[test]
    fn forged_checksums_do_not_authorize_changes() {
        let key = Credential::read_key(&[1; 32][..]).unwrap();
        let mut wire = Vec::new();
        encrypt(
            &[2; 16][..],
            &mut wire,
            Header::new(16, 4096).unwrap(),
            Suite::default(),
            &key,
        )
        .unwrap();
        for index in [6, 8, 48, 84] {
            let mut bad = wire.clone();
            if index == 6 {
                bad[index] = 2;
            } else {
                bad[index] ^= 1;
            }
            seal(&mut bad[..GLOBAL]);
            let sum = super::super::crc(&bad[84..100]);
            bad[76..80].copy_from_slice(&sum.to_le_bytes());
            seal(&mut bad[64..84]);
            assert!(decrypt(&bad, io::sink(), 16, &key).is_err());
        }
    }
}
