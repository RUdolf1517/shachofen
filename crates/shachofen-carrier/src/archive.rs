//! Map encrypted archives to independent PGN segments. Header zero is mandatory.
//! Always call Archive::decrypt before trusting the recovered records.
use super::{Error, decode, decode_prefix, encode};
use shachofen_v2::encrypted::ecc::{Archive, record_lengths};
use std::io::Write;

pub fn write(archive: &Archive, mut dst: impl Write) -> Result<(), Error> {
    let sizes = record_lengths(&archive.global, u64::MAX, archive.records.len())?;
    if sizes.len() != archive.records.len() {
        return Err(Error::Invalid("wrong record count"));
    }
    encode(&archive.global, 0, &mut dst)?;
    for (i, (record, size)) in archive.records.iter().zip(sizes).enumerate() {
        let bytes = record
            .as_deref()
            .filter(|r| r.len() == size)
            .ok_or(Error::Invalid("missing or malformed record"))?;
        encode(bytes, i as u32 + 1, &mut dst)?;
    }
    Ok(())
}

const MARKER: &str = "[Shachofen \"2\"]\n[Segment \"";

fn index(game: &str) -> Result<usize, Error> {
    game.strip_prefix(MARKER)
        .and_then(|s| s.split_once("\"]\n"))
        .and_then(|(id, _)| id.parse::<usize>().ok())
        .and_then(|id| id.checked_sub(1))
        .ok_or(Error::Invalid("bad segment id"))
}

/// Recover slot boundaries, leaving absent or undecodable records as erasures.
/// Reject ambiguous routing (duplicates, reordering and out-of-range indices).
/// Limit the PGN text size before calling this function.
pub fn read(pgn: &str, limit: u64, max_records: usize) -> Result<Archive, Error> {
    let (header, tail) = decode_prefix(pgn, 0, 64)?;
    let global = header
        .try_into()
        .map_err(|_| Error::Invalid("bad global header"))?;
    let sizes = record_lengths(&global, limit, max_records)?;
    let mut records = vec![None; sizes.len()];
    let mut start = 0;
    let mut current = None;
    // Visit each game once, grouping adjacent games with the same segment ID.
    for pos in std::iter::once(0).chain(
        tail.match_indices("\n\n[Shachofen \"2\"]\n[Segment \"")
            .map(|(i, _)| i + 2),
    ) {
        if pos == tail.len() {
            break;
        }
        let slot = index(&tail[pos..])?;
        if slot >= sizes.len() {
            return Err(Error::Invalid("unexpected segment"));
        }
        if let Some(prev) = current {
            if slot < prev {
                return Err(Error::Invalid("segments out of order"));
            }
            if slot == prev {
                if tail[pos..].lines().nth(2) == Some("[Seq \"0\"]") {
                    return Err(Error::Invalid("duplicate segment"));
                }
                continue;
            }
            records[prev] = decode(&tail[start..pos], prev as u32 + 1, sizes[prev]).ok();
        }
        start = pos;
        current = Some(slot);
    }
    if let Some(slot) = current {
        records[slot] = decode(&tail[start..], slot as u32 + 1, sizes[slot]).ok();
    }
    Ok(Archive { global, records })
}
