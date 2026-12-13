#![no_main]
use libfuzzer_sys::fuzz_target;
use shachofen_carrier::{archive, decode, encode};

fuzz_target!(|bytes: &[u8]| {
    if bytes.is_empty() || bytes.len() > 32768 {
        return;
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        let _ = archive::read(text, 16384, 16);
        let _ = decode(text, 0, 64);
    }
    let payload = &bytes[..bytes.len().min(128)];
    let mut pgn = Vec::new();
    encode(payload, 1, &mut pgn).unwrap();
    let text = std::str::from_utf8(&pgn).unwrap();
    assert_eq!(decode(text, 1, payload.len()).unwrap(), payload);
});
