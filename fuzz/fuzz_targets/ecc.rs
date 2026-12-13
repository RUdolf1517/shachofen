#![no_main]
use libfuzzer_sys::fuzz_target;
use shachofen_v2::{
    Header,
    encrypted::{
        Credential, Suite,
        ecc::{Archive, Layout, encrypt},
    },
};
use std::sync::OnceLock;

// Reuse a single synthetic ciphertext in each process. No fixed nonce API.
const DATA: [u8; 4113] = [42; 4113];
static BASE: OnceLock<Archive> = OnceLock::new();

fuzz_target!(|input: &[u8]| {
    let key = Credential::read_key(&[7; 32][..]).unwrap();
    let base = BASE.get_or_init(|| {
        encrypt(
            &DATA[..],
            Header::new(DATA.len() as u64, 4096).unwrap(),
            Suite::default(),
            &key,
            Layout::new(2, 2).unwrap(),
        )
        .unwrap()
    });
    let mut archive = Archive {
        global: base.global,
        records: base.records.clone(),
    };
    for op in input.chunks_exact(4).take(16) {
        let index = usize::from(op[0] % 5);
        let pos = usize::from(u16::from_le_bytes([op[1], op[2]]));
        if index == 4 {
            archive.global[pos % 64] ^= op[3];
        } else if op[3] == 0 {
            archive.records[index] = None;
        } else if let Some(record) = &mut archive.records[index] {
            let at = pos % record.len();
            record[at] ^= op[3];
        }
    }
    let mut out = Vec::new();
    if archive.decrypt(&mut out, DATA.len() as u64, &key).is_ok() {
        assert_eq!(out.as_slice(), DATA);
    } else {
        assert!(out.is_empty());
    }
});
