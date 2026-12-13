use shachofen_carrier::{decode, encode};
fn main() {
    let mut x = 0x5eed_u32;
    let input: Vec<u8> = (0..65536)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    let mut old = Vec::new();
    let v0 = shachofen_core::encode(&input[..], &mut old, &Default::default()).unwrap();
    let mut new = Vec::new();
    let v2 = encode(&input, 1, &mut new).unwrap();
    assert_eq!(
        decode(std::str::from_utf8(&new).unwrap(), 1, input.len()).unwrap(),
        input
    );
    println!("bytes games moves PGN-bytes");
    println!("v0 {} {} {} {}", input.len(), v0.games, v0.moves, old.len());
    println!("v2 {} {} {} {}", input.len(), v2.games, v2.moves, new.len());
    println!(
        "bits/move gain {:.2}%",
        100.0 * (v0.moves as f64 / v2.moves as f64 - 1.0)
    );
}
