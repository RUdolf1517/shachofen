//! Internal M2 experiment. No stable format or CLI support.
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

const VERSION: u8 = 0x83;
const TAG: usize = 16;
const MEMORY: u32 = 65536;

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

    fn key(&self, salt: &[u8]) -> io::Result<SecretBox<[u8; 32]>> {
        let mut out = SecretBox::<[u8; 32]>::default();
        match self {
            Self::Raw(key) => out.expose_secret_mut().copy_from_slice(key.expose_secret()),
            Self::Passphrase(secret) => {
                if secret.expose_secret().is_empty() {
                    return Err(invalid("empty passphrase"));
                }
                let params = Params::new(MEMORY, 3, 1, Some(32)).map_err(|_| auth())?;
                let mut blocks = Zeroizing::new(vec![Block::default(); params.block_count()]);
                Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
                    .hash_password_into_with_memory(
                        secret.expose_secret(),
                        salt,
                        out.expose_secret_mut(),
                        &mut blocks[..],
                    )
                    .map_err(|_| auth())?;
            }
        }
        Ok(out)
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
        if kdf == 1 {
            global[32..48].copy_from_slice(&random[..16]);
        }
        global[48..60].copy_from_slice(&random[16..]);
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

    fn nonce(&self, index: u32) -> Nonce {
        let mut base = [0; 16];
        base[..12].copy_from_slice(&self.global[48..60]);
        let sum = u128::from_le_bytes(base) + u128::from(index);
        let mut result = Nonce::default();
        result.copy_from_slice(&sum.to_le_bytes()[..12]);
        result
    }

    fn aad(&self, c: Chunk) -> [u8; GLOBAL + LOCAL] {
        let mut aad = [0; GLOBAL + LOCAL];
        aad[..GLOBAL].copy_from_slice(&self.global);
        // Both local CRC fields are canonical zeros for AEAD (see format-v2.md).
        aad[GLOBAL..GLOBAL + 12].copy_from_slice(&c.bytes(&[])[..12]);
        aad
    }

    fn cipher(&self, credential: &Credential) -> io::Result<Box<Cipher>> {
        let key = credential.key(&self.global[32..48])?;
        Ok(match self.suite {
            Suite::ChaCha20Poly1305 => Box::new(ChaCha20Poly1305::new(key.expose_secret().into())),
            Suite::Aes256Gcm => Box::new(Aes256Gcm::new(key.expose_secret().into())),
        })
    }

    fn encrypt_record(&self, cipher: &Cipher, c: Chunk, data: &mut [u8]) -> io::Result<Tag> {
        cipher
            .encrypt_in_place_detached(&self.nonce(c.index), &self.aad(c), data)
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
            .decrypt_in_place_detached(&self.nonce(c.index), &self.aad(c), data, &tag)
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
            let p = Profile::new(h, suite, key.kdf(), std::array::from_fn(|i| i as u8));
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
    fn nonce_carry_and_wrap() {
        let p = Profile::new(
            Header::new(0, 4096).unwrap(),
            ChaCha20Poly1305,
            0,
            [255; 28],
        );
        assert_eq!(&p.nonce(1)[..], &[0; 12]);
        assert_eq!(&p.nonce(257)[..], &[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_ne!(p.nonce(0), p.nonce(u32::MAX));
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
