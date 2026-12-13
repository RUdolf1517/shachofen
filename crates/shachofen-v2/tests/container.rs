use shachofen_v2::{DEFAULT_SIZE, Header, decode, encode};
use std::io::{self, Write};

fn pack(data: &[u8], size: u32) -> Vec<u8> {
    let mut wire = Vec::new();
    encode(
        data,
        &mut wire,
        Header::new(data.len() as u64, size).unwrap(),
    )
    .unwrap();
    wire
}

#[test]
fn vectors_and_mutations() {
    let binary: Vec<u8> = (0..16).collect();
    let mut vectors = include_str!("vectors.hex").lines();
    for data in [b"".as_slice(), b"123456789", &binary] {
        let mut wire = pack(data, DEFAULT_SIZE);
        let mut hex = Vec::new();
        for byte in &wire {
            write!(hex, "{byte:02x}").unwrap();
        }
        assert_eq!(hex, vectors.next().unwrap().as_bytes());
        let mut out = Vec::new();
        decode(&wire[..], &mut out, 16).unwrap();
        assert_eq!(out, data);
        for i in 0..wire.len() {
            assert!(decode(&wire[..i], io::sink(), 16).is_err());
            for bit in 0..8 {
                wire[i] ^= 1 << bit;
                let mut dst = Vec::new();
                assert!(decode(&wire[..], &mut dst, 16).is_err());
                assert!(dst.is_empty());
                wire[i] ^= 1 << bit;
            }
        }
        wire.push(0);
        assert!(decode(&wire[..], io::sink(), 16).is_err());
    }
    assert!(vectors.next().is_none());
}

#[test]
fn boundaries_and_offsets() {
    for size in [4096, 4097, DEFAULT_SIZE, 1048576] {
        for len in [size - 1, size, size + 1, 2 * size, 2 * size + 17] {
            let input: Vec<_> = (0..len).map(|i| (i % 251) as u8).collect();
            let wire = pack(&input, size);
            let mut out = Vec::new();
            let h = decode(&wire[..], &mut out, len.into()).unwrap();
            assert_eq!(input, out);
            assert_eq!(h.payload_len(), u64::from(len));
            assert_eq!(h.chunk_size(), size);
            let mut start = 0;
            for c in h.chunks() {
                let pos = c.offset as usize + 20;
                let n = c.length as usize;
                assert_eq!(&wire[pos..pos + n], &input[start..start + n]);
                start += n;
            }
            assert_eq!(start, input.len());
            assert!(decode(&wire[..], io::sink(), u64::from(len - 1)).is_err());
        }
    }
}

#[test]
fn order_and_loss() {
    let wire = pack(&[42; 8192], 4096);
    let (global, body) = wire.split_at(64);
    let (a, b) = body.split_at(4116);
    for bad in [
        [global, b, a].concat(),
        [global, a, a].concat(),
        [global, a].concat(),
        [global, b].concat(),
    ] {
        assert!(decode(&bad[..], io::sink(), 8192).is_err());
    }
}

#[test]
fn bounds_and_declared_lengths() {
    for size in [0, 4095, 1048577, u32::MAX] {
        assert!(Header::new(1, size).is_err());
    }
    let max = u64::from(u32::MAX) * 4096;
    assert!(Header::new(max + 1, 4096).is_err());
    assert!(Header::new(u64::MAX, 4096).is_err());
    let h = Header::new(max, 4096).unwrap();
    assert_eq!(h.chunks().len(), u32::MAX as usize);
    assert!(decode(&h.bytes()[..], io::sink(), max).is_err());
    for length in [2, 4] {
        assert!(encode(&b"abc"[..], io::sink(), Header::new(length, 4096).unwrap()).is_err());
    }
}

#[test]
fn independent_chunk_reads() {
    use shachofen_v2::read_chunk;
    let mut input = vec![0; 4096];
    input.extend_from_slice(b"tail");
    let mut wire = pack(&input, 4096);
    wire[84] ^= 1;
    let mut src = io::Cursor::new(wire);
    assert!(read_chunk(&mut src, 0, 4100).is_err());
    assert_eq!(read_chunk(&mut src, 1, 4100).unwrap(), b"tail");
    assert!(read_chunk(&mut src, 2, 4100).is_err());
    assert!(read_chunk(&mut src, u32::MAX, 4100).is_err());
}
