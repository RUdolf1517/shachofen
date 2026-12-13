//! Internal plaintext container experiment. No confidentiality or authentication.
//! See docs/format-v2.md. Never use as a fallback for an encrypted stream.
#![forbid(unsafe_code)]
use std::io::{self, Error, ErrorKind, Read, Write};

pub const DEFAULT_SIZE: u32 = 65536;
pub const DRAFT: u8 = 0x82;
const GLOBAL: usize = 64;
const LOCAL: usize = 20;

const fn table() -> [u32; 256] {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut v = i as u32;
        let mut n = 0;
        while n < 8 {
            v = (v >> 1) ^ if v & 1 == 1 { 0x82f63b78 } else { 0 };
            n += 1;
        }
        t[i] = v;
        i += 1;
    }
    t
}

fn crc(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = table();
    !data
        .iter()
        .fold(u32::MAX, |v, &b| (v >> 8) ^ TABLE[(v as u8 ^ b) as usize])
}

fn invalid(reason: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, reason)
}

fn eof(mut src: impl Read) -> io::Result<()> {
    match src.read_exact(&mut [0]) {
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => Ok(()),
        Err(e) => Err(e),
        Ok(()) => Err(invalid("trailing bytes")),
    }
}

fn seal(header: &mut [u8]) {
    let end = header.len() - 4;
    header[end..].fill(0);
    let sum = crc(header);
    header[end..].copy_from_slice(&sum.to_le_bytes());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    length: u64,
    size: u32,
    count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub index: u32,
    /// Offset of the chunk header from the beginning of the container.
    pub offset: u64,
    pub length: u32,
}

impl Header {
    pub fn new(length: u64, size: u32) -> io::Result<Self> {
        if !(4096..=1048576).contains(&size) {
            return Err(invalid("invalid chunk size"));
        }
        let count = u32::try_from(length.div_ceil(u64::from(size)))
            .map_err(|_| invalid("too many chunks"))?;
        Ok(Self {
            length,
            size,
            count,
        })
    }

    pub fn payload_len(self) -> u64 {
        self.length
    }
    pub fn chunk_size(self) -> u32 {
        self.size
    }
    pub fn chunks(self) -> impl ExactSizeIterator<Item = Chunk> {
        (0..self.count).map(move |index| {
            let start = u64::from(index) * u64::from(self.size);
            Chunk {
                index,
                offset: GLOBAL as u64 + start + u64::from(index) * LOCAL as u64,
                length: (self.length - start).min(u64::from(self.size)) as u32,
            }
        })
    }

    pub fn bytes(self) -> [u8; GLOBAL] {
        let mut h = [0; GLOBAL];
        h[..4].copy_from_slice(b"SCHF");
        h[4] = DRAFT;
        h[8..12].copy_from_slice(&self.size.to_le_bytes());
        h[12..16].copy_from_slice(&self.count.to_le_bytes());
        h[16..24].copy_from_slice(&self.length.to_le_bytes());
        seal(&mut h);
        h
    }

    /// Reject unsupported profiles and noncanonical fields before allocating.
    pub fn read(mut src: impl Read, max_payload: u64) -> io::Result<Self> {
        let mut h = [0; GLOBAL];
        src.read_exact(&mut h)?;
        let mut size = [0; 4];
        let mut length = [0; 8];
        size.copy_from_slice(&h[8..12]);
        length.copy_from_slice(&h[16..24]);
        let header = Self::new(u64::from_le_bytes(length), u32::from_le_bytes(size))?;
        // Canonical reserialization checks count, version, reserved fields and CRC together.
        if header.bytes() != h {
            return Err(invalid("invalid or unsupported draft header"));
        }
        if header.length > max_payload {
            return Err(invalid("payload exceeds limit"));
        }
        Ok(header)
    }
}

impl Chunk {
    fn bytes(self, data: &[u8]) -> [u8; LOCAL] {
        let mut h = [0; LOCAL];
        h[..4].copy_from_slice(&self.index.to_le_bytes());
        h[4..8].copy_from_slice(&self.length.to_le_bytes());
        h[8..12].copy_from_slice(&self.length.to_le_bytes());
        h[12..16].copy_from_slice(&crc(data).to_le_bytes());
        seal(&mut h);
        h
    }
}

/// Input must contain exactly the declared number of bytes. Discard output on error.
pub fn encode(mut src: impl Read, mut dst: impl Write, header: Header) -> io::Result<()> {
    dst.write_all(&header.bytes())?;
    let mut buf = vec![0; header.size as usize];
    for chunk in header.chunks() {
        let data = &mut buf[..chunk.length as usize];
        src.read_exact(data)?;
        dst.write_all(&chunk.bytes(data))?;
        dst.write_all(data)?;
    }
    eof(src)
}

/// Writes verified chunks incrementally. Stage output until success to avoid
/// publishing a prefix if a later record fails or trailing bytes are found.
pub fn decode(mut src: impl Read, mut dst: impl Write, max_payload: u64) -> io::Result<Header> {
    let header = Header::read(&mut src, max_payload)?;
    let mut buf = vec![0; header.size as usize];
    for chunk in header.chunks() {
        let data = &mut buf[..chunk.length as usize];
        verify_record(&mut src, chunk, data)?;
        dst.write_all(data)?;
    }
    eof(src)?;
    Ok(header)
}

fn verify_record(mut src: impl Read, chunk: Chunk, data: &mut [u8]) -> io::Result<()> {
    let mut h = [0; LOCAL];
    src.read_exact(&mut h)?;
    src.read_exact(data)?;
    if chunk.bytes(data) != h {
        return Err(invalid("invalid chunk or checksum"));
    }
    Ok(())
}

/// Check only the global header and the requested record, starting at offset zero.
/// This does not establish that the rest of the container is intact or present.
pub fn read_chunk(
    mut src: impl Read + io::Seek,
    index: u32,
    max_payload: u64,
) -> io::Result<Vec<u8>> {
    src.rewind()?;
    let header = Header::read(&mut src, max_payload)?;
    let chunk = header
        .chunks()
        .nth(index as usize)
        .ok_or_else(|| invalid("chunk out of range"))?;
    src.seek(io::SeekFrom::Start(chunk.offset))?;
    let mut data = vec![0; chunk.length as usize];
    verify_record(src, chunk, &mut data)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn castagnoli() {
        assert_eq!(crc(b"123456789"), 0xe3069283);
    }
    #[test]
    fn reject_resealed_unsupported_headers() {
        let h = Header::new(1, DEFAULT_SIZE).unwrap();
        for index in (0..8).chain(12..16).chain(24..60) {
            let mut raw = h.bytes();
            raw[index] ^= 1;
            seal(&mut raw);
            assert!(Header::read(&raw[..], 1).is_err());
        }
    }
}
pub mod encrypted;
