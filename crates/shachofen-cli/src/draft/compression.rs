use super::{FORMAT, Failure, LIMIT, Result};
use std::{
    fs::File,
    io::{self, BufRead, Read, Seek, Write},
};
use tempfile::tempfile;

const LARGE: Failure = Failure(2, "input exceeds 1 GiB");

/// The header commits to stored length. Stage pipes or compressed frames
/// in an anonymous temporary file to determine it before sealing any data.
pub(super) fn prepare(mut input: impl Read, compress: bool) -> Result<(File, u64)> {
    let mut file = tempfile()?;
    let mut limited = (&mut input).take(LIMIT + 1);
    let len = if compress {
        file.write_all(&[0; 8])?;
        let mut encoder = zstd::stream::Encoder::new(&mut file, 3)?;
        let n = io::copy(&mut limited, &mut encoder)?;
        encoder.finish()?;
        file.rewind()?;
        file.write_all(&n.to_le_bytes())?;
        n
    } else {
        io::copy(&mut limited, &mut file)?
    };
    if len > LIMIT {
        return Err(LARGE);
    }
    file.rewind()?;
    let stored = file.metadata()?.len();
    Ok((file, stored))
}

/// Never publish a prefix of malformed compressed data, even to stdout.
pub(super) fn unpack(mut input: impl Read, mut out: impl Write) -> Result<()> {
    let mut prefix = [0; 8];
    input.read_exact(&mut prefix).map_err(|_| FORMAT)?;
    let len = u64::from_le_bytes(prefix);
    if len > LIMIT {
        return Err(FORMAT);
    }
    // Reject Zstd skippable frames, including a zero-length replacement.
    let mut magic = [0; 4];
    input.read_exact(&mut magic).map_err(|_| FORMAT)?;
    if magic != [0x28, 0xb5, 0x2f, 0xfd] {
        return Err(FORMAT);
    }
    let mut frame = zstd::stream::Decoder::new(magic.as_slice().chain(input))?.single_frame();
    frame.window_log_max(23)?;
    let mut staged = tempfile()?;
    let mut buf = zeroize::Zeroizing::new([0u8; 65536]);
    let mut remaining = len;
    loop {
        let n = frame.read(&mut *buf).map_err(|_| FORMAT)?;
        if n == 0 {
            break;
        }
        remaining = remaining.checked_sub(n as u64).ok_or(FORMAT)?;
        staged.write_all(&buf[..n])?;
    }
    if remaining != 0 || !frame.finish().fill_buf()?.is_empty() {
        return Err(FORMAT);
    }
    staged.rewind()?;
    io::copy(&mut staged, &mut out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_frame_only() {
        let payload = vec![42; 130000];
        let frame = zstd::encode_all(payload.as_slice(), 3).unwrap();
        let size = (payload.len() as u64).to_le_bytes();
        let wire = [size.as_slice(), &frame].concat();
        let mut out = Vec::new();
        assert!(unpack(wire.as_slice(), &mut out).is_ok());
        assert_eq!(out, payload);
        for bad in [
            [&wire[..], &frame].concat(),
            [&wire[..], &[0]].concat(),
            wire[..wire.len() - 1].to_vec(),
            [
                &0u64.to_le_bytes()[..],
                &[0x50, 0x2a, 0x4d, 0x18, 0, 0, 0, 0],
            ]
            .concat(),
            [&(LIMIT + 1).to_le_bytes()[..], &frame].concat(),
            [&129999u64.to_le_bytes()[..], &frame].concat(),
            [&130001u64.to_le_bytes()[..], &frame].concat(),
        ] {
            out.clear();
            assert!(unpack(bad.as_slice(), &mut out).is_err());
            assert!(out.is_empty());
        }
    }
}
