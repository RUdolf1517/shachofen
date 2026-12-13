//! Inclusive 64-bit interval. Widen only the partition products and 2^64.
use shachofen_core::Error;

const PAD: u8 = 0x55;
const TOP: u64 = 0xff00_0000_0000_0000;
const LOW: u64 = 0x0000_ffff_ffff_ffff;

pub(crate) struct Range {
    lo: u64,
    hi: u64,
    code: u64,
    pending: usize,
    boundary: u8,
    emitted: usize,
    len: usize,
}

impl Range {
    pub fn new(input: &[u8], len: usize) -> Self {
        let mut bytes = [PAD; 8];
        let n = input.len().min(8);
        bytes[..n].copy_from_slice(&input[..n]);
        Self {
            lo: 0,
            hi: u64::MAX,
            code: u64::from_be_bytes(bytes),
            pending: 0,
            boundary: 0,
            emitted: 0,
            len,
        }
    }

    fn width(&self) -> u128 {
        u128::from(self.hi - self.lo) + 1
    }

    pub fn select(&self, radix: usize) -> usize {
        (((u128::from(self.code - self.lo) + 1) * radix as u128 - 1) / self.width()) as usize
    }

    pub fn done(&self) -> bool {
        self.emitted == self.len
    }

    pub fn advance(
        &mut self,
        rank: usize,
        radix: usize,
        input: &[u8],
        mut emit: impl FnMut(u8),
    ) -> Result<(), Error> {
        if self.done() || !(2..=218).contains(&radix) || rank >= radix {
            return Err(Error::Invalid("invalid range symbol"));
        }
        let base = u128::from(self.lo);
        let width = self.width();
        let split = |i: usize| base + width * i as u128 / radix as u128;
        self.lo = split(rank) as u64;
        self.hi = (split(rank + 1) - 1) as u64;
        loop {
            let next = input
                .get(8 + self.emitted + self.pending)
                .copied()
                .unwrap_or(PAD);
            if self.lo & TOP == self.hi & TOP {
                // A deferred byte was FF on the low side of the boundary
                // and 00 on the high side. Remember which side when deferring.
                let first = (self.lo >> 56) as u8;
                if self.emitted + self.pending + 1 > self.len {
                    return Err(Error::Invalid("noncanonical range tail"));
                }
                emit(first);
                for _ in 0..self.pending {
                    emit(if first == self.boundary { 255 } else { 0 });
                }
                self.emitted += self.pending + 1;
                self.pending = 0;
                self.lo <<= 8;
                self.hi = (self.hi << 8) | 255;
                self.code = (self.code << 8) | u64::from(next);
            } else if self.width() <= 1u128 << 48 {
                // The interval straddles one byte boundary. Remove the
                // second byte, preserving the leading byte on each side.
                self.boundary = (self.lo >> 56) as u8;
                self.pending += 1;
                if self.pending + self.emitted >= self.len {
                    return Err(Error::Invalid("range exceeds segment"));
                }
                let shift = |x: u64| (x & TOP) | ((x & LOW) << 8);
                self.lo = shift(self.lo);
                self.hi = shift(self.hi) | 255;
                self.code = shift(self.code) | u64::from(next);
            } else {
                break;
            }
            if self.done() {
                break;
            }
        }
        Ok(())
    }

    pub fn finish(&self) -> Result<(), Error> {
        if !self.done() || !(self.lo..=self.hi).contains(&u64::from_be_bytes([PAD; 8])) {
            return Err(Error::Invalid("incomplete or noncanonical segment"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn roundtrip(input: &[u8], radices: &[usize]) -> usize {
        let mut enc = Range::new(input, input.len());
        let mut dec = Range::new(&[], input.len());
        let mut out = Vec::new();
        let mut max_pending = 0;
        for &radix in radices.iter().cycle().take(8 * input.len() + 32) {
            let rank = enc.select(radix);
            enc.advance(rank, radix, input, |_| {}).unwrap();
            dec.advance(rank, radix, &[], |b| out.push(b)).unwrap();
            max_pending = max_pending.max(dec.pending);
            if enc.done() {
                break;
            }
        }
        enc.finish().unwrap();
        dec.finish().unwrap();
        assert_eq!(input, out);
        max_pending
    }

    #[test]
    fn all_radices_and_byte_values() {
        let bytes: Vec<_> = (0..=255).collect();
        for radix in 2..=218 {
            roundtrip(&bytes, &[radix]);
        }
        for b in 0..=255 {
            roundtrip(&[b], &[20, 20, 19, 21]);
        }
    }

    #[test]
    fn repeated_deferrals_both_sides() {
        for fill in [0, 255] {
            let mut input = [fill; 128];
            input[0] = if fill == 0 { 1 } else { 0 };
            assert!(roundtrip(&input, &[3]) > 100);
        }
    }

    #[test]
    fn invalid_symbols_and_suffix() {
        let mut r = Range::new(&[], 1);
        for (i, n) in [(0, 0), (0, 1), (1, 1), (5, 5), (0, 219)] {
            assert!(r.advance(i, n, &[], |_| {}).is_err());
        }
        assert!(r.finish().is_err());
        for _ in 0..8 {
            r.advance(0, 2, &[], |_| {}).unwrap();
        }
        assert!(r.advance(0, 2, &[], |_| {}).is_err());
    }
}
