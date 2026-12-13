use shachofen_carrier::{MAX_SEGMENT, decode, encode};

const VECTOR: &str = include_str!("vector.pgn");
#[test]
fn python_vector() {
    let mut input = vec![0; 16];
    input[0] = 1;
    input.extend(0..128);
    let mut out = Vec::new();
    let stats = encode(&input, 7, &mut out).unwrap();
    assert!(stats.games > 1);
    let expected = VECTOR.replace("\r\n", "\n") + "\n";
    assert_eq!(out, expected.as_bytes());
    assert_eq!(decode(&expected, 7, input.len()).unwrap(), input);
    assert!(shachofen_core::decode(&out[..], std::io::sink(), &Default::default()).is_err());
}

#[test]
fn reject_bad_framing() {
    let s = VECTOR.replace("\r\n", "\n") + "\n";
    for bad in [
        s.replacen("Shachofen", "Event", 1),
        s.replacen("Seq \"0\"", "Seq \"1\"", 1),
        s.replacen("1. ", "1. Qh9 ", 1),
        s.replacen("1. ", "* ", 1),
        s.replacen("1. ", "2. ", 1),
        s.trim_end().to_owned(),
        s.repeat(2),
    ] {
        assert!(decode(&bad, 7, 144).is_err());
    }
    assert!(decode(&s, 8, 144).is_err());
    for n in [0, 143, 145, MAX_SEGMENT + 1, usize::MAX] {
        assert!(decode(&s, 7, n).is_err());
    }
    assert!(encode(&[], 1, std::io::sink()).is_err());
}

#[test]
fn extremes_and_game_resets() {
    for byte in [0, 1, 85, 128, 255] {
        for len in [1, 7, 8, 9, 512] {
            let data = vec![byte; len];
            let mut out = Vec::new();
            encode(&data, u32::MAX, &mut out).unwrap();
            assert_eq!(
                decode(std::str::from_utf8(&out).unwrap(), u32::MAX, len).unwrap(),
                data
            );
        }
    }
}

#[test]
fn segmented_container() {
    use shachofen_carrier::decode_prefix;
    use shachofen_v2::Header;
    let input: Vec<_> = (0..4113).map(|i| (i % 251) as u8).collect();
    let h = Header::new(input.len() as u64, 4096).unwrap();
    let mut wire = Vec::new();
    shachofen_v2::encode(&input[..], &mut wire, h).unwrap();
    let mut pgn = Vec::new();
    encode(&wire[..64], 0, &mut pgn).unwrap();
    for c in h.chunks() {
        let start = c.offset as usize;
        encode(
            &wire[start..start + 20 + c.length as usize],
            c.index + 1,
            &mut pgn,
        )
        .unwrap();
    }
    let text = std::str::from_utf8(&pgn).unwrap();
    let (mut restored, mut tail) = decode_prefix(text, 0, 64).unwrap();
    let parsed = Header::read(&restored[..], 8192).unwrap();
    for c in parsed.chunks() {
        let (record, rest) = decode_prefix(tail, c.index + 1, 20 + c.length as usize).unwrap();
        restored.extend(record);
        tail = rest;
    }
    assert!(tail.is_empty());
    assert_eq!(restored, wire);
    let mut recovered = Vec::new();
    shachofen_v2::decode(&restored[..], &mut recovered, 8192).unwrap();
    assert_eq!(recovered, input);
}
