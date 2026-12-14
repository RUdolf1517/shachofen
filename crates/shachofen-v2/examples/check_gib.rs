//! Opt-in raw binary 0x87 round trip. Requires more than 1 GiB available RAM.
use sha2::{Digest, Sha256};
use shachofen_v2::{
    DEFAULT_SIZE, Header,
    encrypted::{Credential, MAX_PLAINTEXT, Suite, decrypt, encrypt},
};
use std::io::{self, Read, Write};
use zeroize::Zeroizing;

#[derive(Default)]
struct Sample {
    count: u64,
    hash: Sha256,
}

impl Read for Sample {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min((MAX_PLAINTEXT - self.count) as usize);
        getrandom::fill(&mut buf[..n]).map_err(|_| io::Error::other("random source"))?;
        self.hash.update(&buf[..n]);
        self.count += n as u64;
        Ok(n)
    }
}

impl Write for Sample {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.hash.update(buf);
        self.count += buf.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let mut key = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *key).map_err(|_| io::Error::other("random source"))?;
    let credential = Credential::read_key(&key[..])?;
    let header = Header::new(MAX_PLAINTEXT, DEFAULT_SIZE)?;
    let mut wire = Vec::new();
    wire.try_reserve_exact(MAX_PLAINTEXT as usize + (1 << 20))
        .map_err(io::Error::other)?;
    let mut input = Sample::default();
    let mut output = Sample::default();
    encrypt(&mut input, &mut wire, header, Suite::default(), &credential)?;
    decrypt(&wire, &mut output, MAX_PLAINTEXT, &credential)?;
    let expected = input.hash.finalize();
    if input.count != MAX_PLAINTEXT
        || output.count != input.count
        || output.hash.finalize() != expected
    {
        return Err(io::Error::other("round trip mismatch"));
    }
    println!(
        "0x87 random bytes={} wire={} SHA256={expected:x} verified",
        output.count,
        wire.len()
    );
    Ok(())
}
