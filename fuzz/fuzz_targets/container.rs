#![no_main]
use libfuzzer_sys::fuzz_target;
use shachofen_v2::{decode, encode};

fuzz_target!(|wire: &[u8]| {
    let mut data = Vec::new();
    if let Ok(header) = decode(wire, &mut data, 4 << 20) {
        let mut canonical = Vec::new();
        encode(&data[..], &mut canonical, header).unwrap();
        assert_eq!(wire, canonical);
    }
});
