//! Single request on stdin. Never print data or diagnostics on failure.
#![forbid(unsafe_code)]
use shachofen_v2::encrypted::messages::{MAX_MESSAGE, MAX_WIRE, open, seal};
use std::io::{self, Read, Write};
use zeroize::Zeroizing;

fn run() -> io::Result<()> {
    let mut src = io::stdin().lock();
    let mut frame = [0; 5];
    src.read_exact(&mut frame)?;
    let [op, a, b, c, d] = frame;
    let size = u32::from_be_bytes([a, b, c, d]) as usize;
    if op > 1 || size > if op == 0 { MAX_MESSAGE } else { MAX_WIRE } {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut key = Zeroizing::new([0; 32]);
    src.read_exact(&mut *key)?;
    let mut input = Zeroizing::new(vec![0; size]);
    src.read_exact(&mut input)?;
    if src.read(&mut [0])? != 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut dst = io::stdout().lock();
    if op == 0 {
        dst.write_all(&seal(&key, &input)?)?;
    } else {
        dst.write_all(&open(&key, &input)?)?;
    }
    dst.flush()
}

fn main() -> std::process::ExitCode {
    if run().is_ok() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}
