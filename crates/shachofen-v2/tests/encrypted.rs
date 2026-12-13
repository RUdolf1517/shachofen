use shachofen_v2::{
    Header,
    encrypted::{Credential, Suite, decrypt, encrypt},
};
use std::io;

fn key() -> Credential {
    Credential::read_key(&[7; 32][..]).unwrap()
}
fn pack(data: &[u8], suite: Suite) -> Vec<u8> {
    let mut wire = Vec::new();
    encrypt(
        data,
        &mut wire,
        Header::new(data.len() as u64, 4096).unwrap(),
        suite,
        &key(),
    )
    .unwrap();
    wire
}

fn reject(wire: &[u8], credential: &Credential, limit: u64) {
    let mut out = Vec::new();
    let err = decrypt(wire, &mut out, limit, credential).unwrap_err();
    assert_eq!(err.to_string(), "authentication failed");
    assert!(out.is_empty());
}

#[test]
fn roundtrip_and_freshness() {
    for suite in [Suite::ChaCha20Poly1305, Suite::Aes256Gcm] {
        for n in [0, 1, 4095, 4096, 4097, 8192, 9000] {
            let data: Vec<_> = (0..n).map(|i| (i % 251) as u8).collect();
            let a = pack(&data, suite);
            let b = pack(&data, suite);
            assert_ne!(a[32..60], b[32..60]);
            assert_ne!(a[84..], b[84..]);
            let mut out = Vec::new();
            decrypt(&a, &mut out, n, &key()).unwrap();
            assert_eq!(data, out);
            reject(&a, &Credential::read_key(&[0; 32][..]).unwrap(), n);
            if n > 0 {
                reject(&a, &key(), n - 1);
            }
        }
    }
}

#[test]
fn no_partial_plaintext() {
    for suite in [Suite::ChaCha20Poly1305, Suite::Aes256Gcm] {
        let mut wire = pack(&[5; 8192], suite);
        let (g, records) = wire.split_at(64);
        let (a, b) = records.split_at(4096 + 36);
        for bad in [
            [g, b, a].concat(),
            [g, a, a].concat(),
            [g, a].concat(),
            [g, b].concat(),
        ] {
            reject(&bad, &key(), 8192);
        }
        *wire.last_mut().unwrap() ^= 1;
        reject(&wire, &key(), 8192);
    }
}

#[test]
fn altered_or_truncated_streams() {
    for suite in [Suite::ChaCha20Poly1305, Suite::Aes256Gcm] {
        let mut wire = pack(b"example", suite);
        for i in 0..wire.len() {
            reject(&wire[..i], &key(), 7);
            wire[i] ^= 1;
            reject(&wire, &key(), 7);
            wire[i] ^= 1;
        }
        wire.push(0);
        reject(&wire, &key(), 7);
        let mut empty = pack(&[], suite);
        empty.truncate(64);
        reject(&empty, &key(), 0);
    }
}

#[test]
fn key_and_profile_boundaries() {
    for len in [0, 31, 33, 64] {
        assert!(Credential::read_key(&[0; 64][..len]).is_err());
    }
    let h = Header::new(0, 4096).unwrap();
    let pass = Credential::Passphrase(Vec::new().into());
    assert!(encrypt(io::empty(), io::sink(), h, Suite::default(), &pass).is_err());
    reject(&h.bytes(), &key(), 0);
    let encrypted = pack(b"", Suite::default());
    assert!(shachofen_v2::decode(&encrypted[..], io::sink(), 0).is_err());
    reject(&encrypted, &pass, 0);
}

#[test]
fn fresh_salts_and_wrong_password() {
    let credential = Credential::Passphrase(b"example".to_vec().into());
    let mut a = Vec::new();
    let mut b = Vec::new();
    for dst in [&mut a, &mut b] {
        encrypt(
            &b"abc"[..],
            dst,
            Header::new(3, 4096).unwrap(),
            Suite::default(),
            &credential,
        )
        .unwrap();
    }
    assert_ne!(a[32..48], b[32..48]);
    assert_ne!(a[32..60], b[32..60]);
    reject(&a, &Credential::Passphrase(b"wrong".to_vec().into()), 3);
}

#[test]
fn encrypted_limits_precede_output() {
    use shachofen_v2::encrypted::{
        MAX_PASSPHRASE, MAX_PLAINTEXT, MAX_STORED,
        ecc::{Encoder, Layout},
    };
    for len in [0, 1, MAX_PASSPHRASE, MAX_PASSPHRASE + 1] {
        assert_eq!(
            Credential::from_passphrase(&vec![7; len]).is_ok(),
            (1..=MAX_PASSPHRASE).contains(&len)
        );
    }
    let mut out = Vec::new();
    let pass = Credential::Passphrase(vec![42; MAX_PASSPHRASE + 1].into());
    assert!(
        encrypt(
            io::empty(),
            &mut out,
            Header::new(0, 4096).unwrap(),
            Suite::default(),
            &pass
        )
        .is_err()
    );
    assert!(out.is_empty());
    for suite in [Suite::ChaCha20Poly1305, Suite::Aes256Gcm] {
        let header = Header::new(MAX_PLAINTEXT + 1, 4096).unwrap();
        assert!(encrypt(io::empty(), &mut out, header, suite, &key()).is_err());
        assert!(out.is_empty());
        for (compressed, limit) in [(false, MAX_PLAINTEXT), (true, MAX_STORED)] {
            let encoder = Encoder {
                header: Header::new(limit + 1, 4096).unwrap(),
                suite,
                layout: Layout::default(),
                compressed,
            };
            assert!(
                encoder
                    .write(io::empty(), &key(), Vec::new(), |_, bytes| {
                        out.extend_from_slice(bytes);
                        Ok(())
                    })
                    .is_err()
            );
            assert!(out.is_empty());
        }
    }
}
