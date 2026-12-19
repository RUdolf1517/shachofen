use proptest::prelude::*;
use shachofen_core::{decode, encode, format::chunk_width};
#[test]
fn widths() {
    for n in 0..=218 {
        let k = chunk_width(n);
        assert!(n == 0 || ((1 << k) <= n && n < 2 << k));
    }
}
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn c1_roundtrip(data in prop::collection::vec(any::<u8>(), 0..512)) {
        let mut pgn = Vec::new();
        let mut out = Vec::new();
        let enc = encode(&data[..], &mut pgn, &Default::default())?;
        let dec = decode(&pgn[..], &mut out, &Default::default())?;
        prop_assert_eq!(enc.games, dec.games);
        prop_assert_eq!(enc.moves, dec.moves);
        prop_assert_eq!(enc.bytes_out, pgn.len() as u64);
        prop_assert_eq!(dec.bytes_in, enc.bytes_out);
        prop_assert_eq!(enc.bytes_in, dec.bytes_out);
        prop_assert_eq!(out, data);
    }
}

#[test]
fn parallel_batches_preserve_game_order_and_final_width() {
    let data: Vec<u8> = (0..4096).map(|i| (i * 137) as u8).collect();
    let mut pgn = Vec::new();
    let stats = encode(&data[..], &mut pgn, &Default::default()).unwrap();
    assert!(stats.games > 16);
    let mut out = Vec::new();
    decode(&pgn[..], &mut out, &Default::default()).unwrap();
    assert_eq!(data, out);
}

#[test]
fn rejects_oversized_lines() {
    let bytes = vec![b' '; 65537];
    assert!(decode(&bytes[..], std::io::sink(), &Default::default()).is_err());
}

#[test]
fn tags_and_move_numbers() {
    use shachofen_core::pgn::parse;
    for text in [
        "[Event \"x\" \"y\"]\n*",
        "[Site \"unterminated\\\"]\n*",
        "0. a3 a5 *",
        "1... a3 a5 *",
        "1. a3 2... a5 *",
        "1. a3 a5 1. a4 *",
        "4294967296. a3 *",
    ] {
        assert!(parse(text.as_bytes(), |_| Ok(())).is_err(), "{text}");
    }
    let valid = "[Event \"a\\\"b\"]\r\n1.a3 1...a5 *\n\n1. a3 a5 *";
    assert!(parse(valid.as_bytes(), |_| Ok(())).is_ok());
}

#[test]
fn strict_v0_preserves_the_forced_move_bit() {
    // Golden output from legacy/decode.py. After 55 bits the only legal
    // reply to Qg6+ is hxg6. Python pads index zero as "0" even at width 0.
    let pgn = b"1. d3 f6 2. Bh6 c5 3. b4 b6 4. e4 f5 5. a4 c4 6. Qg4 Na6 7. Qg6+ hxg6 *";
    let opts = shachofen_core::DecodeOptions {
        strict_v0: true,
        ..Default::default()
    };
    let mut output = Vec::new();
    decode(&pgn[..], &mut output, &opts).unwrap();
    assert_eq!(output, [0x8d, 0xb6, 0x63, 0xef, 0x0b, 0x30, 0xfa]);
    assert!(matches!(
        decode(&pgn[..], std::io::sink(), &Default::default()),
        Err(shachofen_core::Error::Invalid(_))
    ));
}

#[test]
fn empty_games_do_not_reorder_or_trim_pending_bits() {
    // Each game contributes four bits. The batch limit is 256 games.
    let pgn = format!("1. a3 *\n{}1. a4 *\n*", "*\n".repeat(256));
    let mut output = Vec::new();
    let stats = decode(pgn.as_bytes(), &mut output, &Default::default()).unwrap();
    assert_eq!((stats.games, stats.moves), (259, 2));
    assert_eq!(output, [1]);
}

#[test]
fn decode_progress_includes_pending_tail_and_batched_input() {
    use std::cell::RefCell;
    for strict_v0 in [false, true] {
        for games in [1, 520] {
            let input = "1. a3 a5 *\n".repeat(games);
            let snapshots = RefCell::new(Vec::new());
            let mut out = Vec::new();
            let stats = shachofen_core::decode(
                input.as_bytes(),
                &mut out,
                &shachofen_core::DecodeOptions {
                    strict_v0,
                    progress: Some(&|s| {
                        snapshots
                            .borrow_mut()
                            .push([s.games, s.moves, s.bytes_in, s.bytes_out])
                    }),
                    ..Default::default()
                },
            )
            .unwrap();
            let seen = snapshots.into_inner();
            assert_eq!(seen.len(), games + 1);
            assert_eq!(seen[0][2], 11);
            assert!(seen.windows(2).all(|w| (0..4).all(|i| w[0][i] <= w[1][i])));
            if games > 1 {
                assert_eq!(seen[1][2], 257 * 11);
                assert_eq!(seen[257][2], 513 * 11);
            }
            let totals = [stats.games, stats.moves, stats.bytes_in, stats.bytes_out];
            assert_eq!(seen.last(), Some(&totals));
            assert_eq!(
                totals,
                [
                    games as u64,
                    2 * games as u64,
                    input.len() as u64,
                    games as u64
                ]
            );
            assert_eq!(out.len(), games);
        }
    }
}
