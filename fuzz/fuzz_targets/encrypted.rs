#![no_main]
use libfuzzer_sys::fuzz_target;
use shachofen_v2::encrypted::{decrypt, Credential};

fuzz_target!(|wire: &[u8]| {
    let key = Credential::read_key(&(0..32).collect::<Vec<u8>>()[..]).unwrap();
    let mut output = Vec::new();
    if decrypt(wire, &mut output, 4 << 20, &key).is_err() {
        assert!(output.is_empty());
    }
});
