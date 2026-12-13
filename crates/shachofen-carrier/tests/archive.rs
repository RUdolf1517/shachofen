use shachofen_carrier::archive::{read, write};
use shachofen_v2::{
    Header,
    encrypted::{
        Credential, Suite,
        ecc::{Layout, encrypt},
    },
};

#[test]
fn encrypted_pgn_loss_and_corruption() {
    let key = Credential::read_key(&[5; 32][..]).unwrap();
    let input: Vec<_> = (0..4113).map(|n| (n % 251) as u8).collect();
    let a = encrypt(
        &input[..],
        Header::new(4113, 4096).unwrap(),
        Suite::Aes256Gcm,
        &key,
        Layout::default(),
    )
    .unwrap();
    let mut pgn = Vec::new();
    write(&a, &mut pgn).unwrap();
    let s = String::from_utf8(pgn).unwrap();
    let segment = |i| {
        s.find(&format!("[Shachofen \"2\"]\n[Segment \"{i}\"]"))
            .unwrap()
    };
    let (one, two, three, four) = (segment(1), segment(2), segment(3), segment(4));
    let intact = read(&s, 4113, 4).unwrap();
    assert_eq!(intact.records, a.records);
    let mut damaged = s[..one].to_owned();
    damaged.push_str(&s[two..].replacen("1. ", "1. Qh9 ", 1));
    let recovered = read(&damaged, 4113, 4).unwrap();
    let mut out = Vec::new();
    assert_eq!(recovered.decrypt(&mut out, 4113, &key).unwrap(), [0, 1]);
    assert_eq!(input, out);
    let lost = read(&[&s[..one], &s[four..]].concat(), 4113, 4).unwrap();
    out.clear();
    assert!(lost.decrypt(&mut out, 4113, &key).is_err());
    assert!(out.is_empty());
    assert!(read(&s[one..], 4113, 4).is_err());
    assert!(read(&s, 4113, 3).is_err());
    assert!(read(&[&s[..three], &s[two..]].concat(), 4113, 4).is_err());
    assert!(read(&[&s[..one], &s[two..three], &s[one..]].concat(), 4113, 4).is_err());
    let first_game = s[one..].find("*\n\n").unwrap() + one + 3;
    let missing = read(&[&s[..one], &s[first_game..]].concat(), 4113, 4).unwrap();
    assert_eq!(missing.decrypt(&mut out, 4113, &key).unwrap(), [0]);
    assert_eq!(out, input);
}
