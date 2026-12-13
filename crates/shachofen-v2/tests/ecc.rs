use shachofen_v2::{
    Header,
    encrypted::{
        Credential, Suite,
        ecc::{self, Archive, Layout, record_lengths},
    },
};
use std::io;

fn key() -> Credential {
    Credential::read_key(&[42; 32][..]).unwrap()
}
fn build(n: usize, layout: Layout) -> (Vec<u8>, Archive) {
    let input: Vec<_> = (0..n).map(|i| (i % 251) as u8).collect();
    let archive = ecc::encrypt(
        &input[..],
        Header::new(n as u64, 4096).unwrap(),
        Suite::default(),
        &key(),
        layout,
    )
    .unwrap();
    (input, archive)
}
fn recover(a: &Archive, input: &[u8], expected: &[u32]) {
    let mut out = Vec::new();
    assert_eq!(
        a.decrypt(&mut out, input.len() as u64, &key()).unwrap(),
        expected
    );
    assert_eq!(out, input);
}
fn reject(a: &Archive, cred: &Credential) -> String {
    let mut out = Vec::new();
    let e = a.decrypt(&mut out, 1 << 20, cred).unwrap_err();
    assert!(out.is_empty());
    e.to_string()
}

#[test]
fn every_default_pair() {
    let (input, mut a) = build(8 * 4096 - 33, Layout::default());
    assert_eq!(a.records.len(), 10);
    for i in 0..10 {
        for j in i + 1..10 {
            let x = a.records[i].take();
            let y = a.records[j].take();
            let expected: Vec<_> = [i as u32, j as u32]
                .into_iter()
                .filter(|&x| x < 8)
                .collect();
            recover(&a, &input, &expected);
            a.records[i] = x;
            a.records[j] = y;
        }
    }
}

#[test]
fn separate_groups_and_late_failure() {
    let (input, mut a) = build(5 * 4096 + 9, Layout::new(3, 2).unwrap());
    assert_eq!(
        record_lengths(&a.global, input.len() as u64, 10).unwrap(),
        [4132, 4132, 4132, 4132, 4132, 45, 4152, 4152, 4152, 4152]
    );
    assert!(record_lengths(&a.global, 1 << 20, 9).is_err());
    assert!(record_lengths(&a.global, 100, 10).is_err());
    a.records[0].as_mut().unwrap()[21] ^= 1;
    a.records[1].as_mut().unwrap().pop();
    a.records[4].as_mut().unwrap()[4131] ^= 1;
    a.records[8].as_mut().unwrap()[32] ^= 1;
    recover(&a, &input, &[0, 1, 4]);
    a.records[5] = None;
    assert!(reject(&a, &key()).contains("[4, 5, 8]"));
}

#[test]
fn empty_and_short_groups() {
    for n in [0, 1, 4096, 4097] {
        let (input, mut a) = build(n, Layout::default());
        let count = a.records.len() - 2;
        for r in &mut a.records[..count] {
            *r = None;
        }
        recover(&a, &input, &(0..count as u32).collect::<Vec<_>>());
    }
}

#[test]
fn profile_and_key_mismatch() {
    let (_, mut a) = build(3, Layout::default());
    reject(&a, &Credential::read_key(&[99; 32][..]).unwrap());
    for i in [4, 5, 7, 12, 24, 28, 48, 60] {
        a.global[i] ^= 1;
        reject(&a, &key());
        a.global[i] ^= 1;
    }
    a.records.pop();
    reject(&a, &key());
    for (k, m) in [(0, 1), (17, 0), (1, 9), (u32::MAX, u32::MAX)] {
        assert!(Layout::new(k, m).is_err());
    }
    assert!(
        ecc::encrypt(
            io::empty(),
            Header::new(u64::from(u32::MAX) * 4096, 4096).unwrap(),
            Suite::default(),
            &key(),
            Layout::default()
        )
        .is_err()
    );
}

#[test]
fn no_parity_uses_m2() {
    let (input, mut a) = build(4097, Layout::new(8, 0).unwrap());
    assert_eq!(a.global[4], 0x83);
    assert_eq!(a.records.len(), 2);
    recover(&a, &input, &[]);
    let mut wire = a.global.to_vec();
    for r in a.records.iter().flatten() {
        wire.extend(r);
    }
    let mut out = Vec::new();
    shachofen_v2::encrypted::decrypt(&wire, &mut out, 4097, &key()).unwrap();
    assert_eq!(out, input);
    a.records[1] = None;
    reject(&a, &key());
}

#[test]
fn independent_two_plus_two_parity() {
    // Interpolate a line through (0,a) and (1,b) in GF(256), modulus 0x11d.
    let (_, archive) = build(4113, Layout::new(2, 2).unwrap());
    let bytes = |i: usize| archive.records[i].as_deref().unwrap();
    for (i, &a) in bytes(0).iter().enumerate() {
        let b = bytes(1).get(i).copied().unwrap_or(0);
        let slope = a ^ b;
        let twice = (slope << 1) ^ if slope & 128 != 0 { 0x1d } else { 0 };
        assert_eq!(bytes(2)[20 + i], a ^ twice);
        assert_eq!(bytes(3)[20 + i], b ^ twice);
    }
}

#[test]
fn inspection_separates_crc_and_authentication() {
    use ecc::Status::{Invalid, Missing, ValidCrc};
    let (_, mut a) = build(7, Layout::new(1, 1).unwrap());
    assert_eq!(a.inspect(7).unwrap(), [ValidCrc, ValidCrc]);
    assert!(a.inspect(6).is_err());
    a.records[1] = None;
    *a.records[0].as_mut().unwrap().last_mut().unwrap() ^= 1;
    assert_eq!(a.inspect(7).unwrap(), [ValidCrc, Missing]);
    reject(&a, &key());
    a.records[0].as_mut().unwrap()[20] ^= 1;
    assert_eq!(a.inspect(7).unwrap(), [Invalid, Missing]);
    a.records[0] = Some(vec![0]);
    assert_eq!(a.inspect(7).unwrap(), [Invalid, Missing]);
}
