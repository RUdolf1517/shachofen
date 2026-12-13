//! Draft 0x84. Keep lost frames as None in their original slots.
//! The caller owns the complete encrypted archive. No plaintext is released
//! until all groups have passed authentication.
use super::{Chunk, Credential, GLOBAL, Header, LOCAL, Profile, Suite, TAG, auth, invalid, seal};
use erase::galois_8::ReedSolomon;
use std::io::{self, Read, Write};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    data: u32,
    parity: u32,
}

impl Default for Layout {
    fn default() -> Self {
        Self { data: 8, parity: 2 }
    }
}

impl Layout {
    /// Zero parity uses the original 0x83 encrypted profile.
    pub fn new(data: u32, parity: u32) -> io::Result<Self> {
        if !(1..=16).contains(&data) || parity > 8 {
            return Err(invalid("unsupported group size"));
        }
        Ok(Self { data, parity })
    }

    fn apply(self, p: &mut Profile) -> io::Result<u32> {
        let n = p.header.count.max(1);
        let total = n
            .div_ceil(self.data)
            .checked_mul(self.parity)
            .and_then(|extras| n.checked_add(extras))
            .ok_or_else(auth)?;
        if self.parity != 0 {
            p.global[4] = 0x84;
            p.global[5] = 3;
            p.global[24..28].copy_from_slice(&self.data.to_le_bytes());
            p.global[28..32].copy_from_slice(&self.parity.to_le_bytes());
            seal(&mut p.global);
        }
        Ok(total)
    }

    fn codec(self) -> io::Result<Option<ReedSolomon>> {
        if self.parity == 0 {
            return Ok(None);
        }
        ReedSolomon::new(self.data as usize, self.parity as usize)
            .map(Some)
            .map_err(|_| invalid("invalid Reed-Solomon layout"))
    }

    fn read(g: &[u8; GLOBAL]) -> io::Result<Self> {
        if g[4] == 0x83 {
            return Self::new(1, 0);
        }
        let mut k = [0; 4];
        let mut m = [0; 4];
        k.copy_from_slice(&g[24..28]);
        m.copy_from_slice(&g[28..32]);
        Self::new(u32::from_le_bytes(k), u32::from_le_bytes(m))
    }
}

/// Data slots first, followed by parity in group order. Slot i maps to PGN segment i+1.
pub struct Archive {
    pub global: [u8; GLOBAL],
    pub records: Vec<Option<Vec<u8>>>,
}

fn parity_record(index: u32, block: &[u8]) -> Vec<u8> {
    let c = Chunk {
        index,
        offset: 0,
        length: block.len() as u32,
    };
    let mut record = Vec::with_capacity(LOCAL + block.len());
    record.extend(c.bytes(block));
    record.extend_from_slice(block);
    record
}

pub fn encrypt(
    mut src: impl Read,
    header: Header,
    suite: Suite,
    key: &Credential,
    layout: Layout,
) -> io::Result<Archive> {
    let mut random = [0; 28];
    getrandom::fill(&mut random).map_err(|_| io::Error::other("randomness unavailable"))?;
    let mut p = Profile::new(header, suite, key.kdf(), random);
    layout.apply(&mut p)?;
    let cipher = p.cipher(key)?;
    let mut records = Vec::new();
    let mut buf = Zeroizing::new(vec![0; header.size as usize]);
    for c in p.records() {
        let data = &mut buf[..c.length as usize];
        src.read_exact(data)?;
        let tag = p.encrypt_record(&*cipher, c, data)?;
        let mut record = Vec::with_capacity(LOCAL + data.len() + TAG);
        record.extend(c.bytes(data));
        record.extend_from_slice(data);
        record.extend_from_slice(&tag);
        records.push(Some(record));
    }
    crate::eof(src)?;
    if let Some(rs) = layout.codec()? {
        let block = header.size as usize + LOCAL + TAG;
        let k = layout.data as usize;
        let m = layout.parity as usize;
        let n = records.len();
        for start in (0..n).step_by(k) {
            let mut shards = vec![vec![0; block]; k + m];
            for (dst, record) in shards.iter_mut().zip(&records[start..n.min(start + k)]) {
                let bytes = record.as_deref().ok_or_else(auth)?;
                dst[..bytes.len()].copy_from_slice(bytes);
            }
            rs.encode(&mut shards)
                .map_err(|_| invalid("parity encoding failed"))?;
            for parity in &shards[k..] {
                records.push(Some(parity_record(records.len() as u32, parity)));
            }
        }
    }
    Ok(Archive {
        global: p.global,
        records,
    })
}

fn failure(indices: &[u32]) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("unrecoverable record indices {indices:?}"),
    )
}

impl Archive {
    /// Return indices of reconstructed data records. Parity is disposable.
    /// Stage the destination separately if writes themselves may fail.
    pub fn decrypt(
        &self,
        mut dst: impl Write,
        limit: u64,
        key: &Credential,
    ) -> io::Result<Vec<u32>> {
        let mut p = Profile::fields(&self.global, limit, key.kdf())?;
        let layout = Layout::read(&self.global)?;
        let total = layout.apply(&mut p)?;
        if p.global != self.global || total as usize != self.records.len() {
            return Err(auth());
        }
        let cipher = p.cipher(key)?;
        let codec = layout.codec()?;
        let block = p.header.size as usize + LOCAL + TAG;
        let k = layout.data as usize;
        let m = layout.parity as usize;
        let n = p.header.count.max(1) as usize;
        let mut data = p.records();
        let mut fixed = Vec::new();
        let mut scratch = Zeroizing::new(vec![0; p.header.size as usize]);
        for group in 0..n.div_ceil(k) {
            let chunks: Vec<_> = data.by_ref().take(k).collect();
            let mut lost = Vec::new();
            for c in &chunks {
                let plain = &mut scratch[..c.length as usize];
                if self.records[c.index as usize]
                    .as_deref()
                    .is_none_or(|r| p.open_record(&*cipher, *c, r, plain).is_err())
                {
                    lost.push(c.index);
                }
            }
            if lost.is_empty() {
                continue;
            }
            let Some(rs) = &codec else {
                return Err(failure(&lost));
            };
            let mut shards = Vec::with_capacity(k + m);
            for c in &chunks {
                let bytes = self.records[c.index as usize]
                    .as_deref()
                    .filter(|_| !lost.contains(&c.index));
                shards.push(bytes.map(|r| {
                    let mut b = vec![0; block];
                    b[..r.len()].copy_from_slice(r);
                    b
                }));
            }
            shards.resize_with(k, || Some(vec![0; block]));
            let first = n + group * m;
            for (offset, record) in self.records[first..first + m].iter().enumerate() {
                let i = first + offset;
                let mut buf = vec![0; block];
                let c = Chunk {
                    index: i as u32,
                    offset: 0,
                    length: block as u32,
                };
                if record.as_deref().is_some_and(|r| {
                    r.len() == LOCAL + block && crate::verify_record(r, c, &mut buf).is_ok()
                }) {
                    shards.push(Some(buf));
                } else {
                    lost.push(c.index);
                    shards.push(None);
                }
            }
            if lost.len() > m {
                return Err(failure(&lost));
            }
            rs.reconstruct_data(&mut shards)
                .map_err(|_| failure(&lost))?;
            for (c, slot) in chunks.iter().zip(shards) {
                if !lost.contains(&c.index) {
                    continue;
                }
                let mut record = slot.ok_or_else(auth)?;
                let end = LOCAL + c.length as usize + TAG;
                if record[end..].iter().any(|&b| b != 0) {
                    return Err(failure(&lost));
                }
                record.truncate(end);
                p.open_record(&*cipher, *c, &record, &mut scratch[..c.length as usize])
                    .map_err(|_| failure(&lost))?;
                fixed.push((c.index, record));
            }
        }
        let mut repairs = fixed.iter().peekable();
        for c in p.records() {
            let record = if let Some((_, r)) = repairs.next_if(|(i, _)| *i == c.index) {
                r.as_slice()
            } else {
                self.records[c.index as usize].as_deref().ok_or_else(auth)?
            };
            let plain = &mut scratch[..c.length as usize];
            p.open_record(&*cipher, c, record, plain)?;
            dst.write_all(plain)?;
        }
        Ok(fixed.into_iter().map(|(i, _)| i).collect())
    }
}

/// Compute expected slot lengths from a canonical but unauthenticated header.
/// Both caller limits are checked before allocating the slot table.
pub fn record_lengths(
    global: &[u8; GLOBAL],
    limit: u64,
    max_records: usize,
) -> io::Result<Vec<usize>> {
    if global[7] > 1 {
        return Err(auth());
    }
    let mut p = Profile::fields(global, limit, global[7])?;
    let layout = Layout::read(global)?;
    let total = layout.apply(&mut p)? as usize;
    if p.global != *global || total > max_records {
        return Err(auth());
    }
    let mut sizes = Vec::new();
    sizes
        .try_reserve_exact(total)
        .map_err(|_| invalid("record table too large"))?;
    sizes.extend(p.records().map(|c| LOCAL + c.length as usize + TAG));
    sizes.resize(total, 2 * LOCAL + p.header.size as usize + TAG);
    Ok(sizes)
}

/// Structural checks only. The CRC does not cover the AEAD tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Missing,
    Invalid,
    ValidCrc,
}

impl Archive {
    pub fn inspect(&self, limit: u64) -> io::Result<Vec<Status>> {
        let sizes = record_lengths(&self.global, limit, self.records.len())?;
        if sizes.len() != self.records.len() {
            return Err(auth());
        }
        let n = Profile::fields(&self.global, limit, self.global[7])?
            .header
            .count
            .max(1) as usize;
        Ok(sizes
            .into_iter()
            .enumerate()
            .map(|(i, size)| {
                let Some(r) = &self.records[i] else {
                    return Status::Missing;
                };
                if r.len() != size {
                    return Status::Invalid;
                }
                let end = if i < n { size - TAG } else { size };
                let chunk = Chunk {
                    index: i as u32,
                    offset: 0,
                    length: (end - LOCAL) as u32,
                };
                if r[..LOCAL] == chunk.bytes(&r[LOCAL..end]) {
                    Status::ValidCrc
                } else {
                    Status::Invalid
                }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forged_parity_with_valid_crc_fails_authentication() {
        let key = Credential::read_key(&[42; 32][..]).unwrap();
        let mut a = encrypt(
            &[9; 64][..],
            Header::new(64, 4096).unwrap(),
            Suite::Aes256Gcm,
            &key,
            Layout::new(1, 1).unwrap(),
        )
        .unwrap();
        let mut block = a.records[1].take().unwrap()[LOCAL..].to_vec();
        // k=1 gives a copy. Change ciphertext and recompute every CRC.
        block[LOCAL] ^= 1;
        let c = Chunk {
            index: 0,
            offset: 0,
            length: 64,
        };
        let h = c.bytes(&block[LOCAL..LOCAL + 64]);
        block[..LOCAL].copy_from_slice(&h);
        a.records[1] = Some(parity_record(1, &block));
        a.records[0] = None;
        let mut out = Vec::new();
        assert!(a.decrypt(&mut out, 64, &key).is_err());
        assert!(out.is_empty());
    }
}
