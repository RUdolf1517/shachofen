//! Map encrypted archives to independent PGN segments. Header zero is mandatory.
//! Always call Archive::decrypt before trusting the recovered records.
use super::{Error, decode, encode};
use shachofen_v2::encrypted::ecc::{Archive, record_lengths};
use std::io::{BufRead, Read, Write};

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

pub fn read(pgn: &str, limit: u64, max_records: usize) -> Result<Archive, Error> {
    read_stream(pgn.as_bytes(), limit, max_records)
}

/// Buffer one PGN segment at a time. The resulting archive retains binary
/// records for recovery. Bound total input separately for untrusted streams.
pub fn read_stream(
    mut input: impl BufRead,
    limit: u64,
    max_records: usize,
) -> Result<Archive, Error> {
    const MAX_TEXT: usize = 64 << 20;
    let mut text = String::new();
    let mut current = 0usize;
    let mut global = None;
    let mut sizes = Vec::new();
    let mut records = Vec::new();
    loop {
        let start = text.len();
        // Keep the first three tag lines of the following game as lookahead.
        let mut line = |s: &mut String| -> Result<usize, Error> {
            let n = input
                .by_ref()
                .take((MAX_TEXT + 1 - s.len()) as u64)
                .read_line(s)?;
            if s.len() > MAX_TEXT {
                return Err(Error::Invalid("oversized PGN segment"));
            }
            Ok(n)
        };
        let eof = line(&mut text)? == 0;
        if !eof && &text[start..] != "[Shachofen \"2\"]\n" {
            continue;
        }
        let mut next = 0;
        if !eof {
            let tag = text.len();
            line(&mut text)?;
            let id = text[tag..]
                .strip_prefix("[Segment \"")
                .and_then(|s| s.strip_suffix("\"]\n"))
                .ok_or(Error::Invalid("bad segment tag"))?;
            next = id
                .parse::<u32>()
                .map_err(|_| Error::Invalid("bad segment id"))? as usize;
            if id != next.to_string() || next < current || (start == 0 && next != 0) {
                return Err(Error::Invalid("unexpected segment"));
            }
            let seq = text.len();
            line(&mut text)?;
            if next == current {
                if start != 0 && text[seq..].trim_end() == "[Seq \"0\"]" {
                    return Err(Error::Invalid("duplicate segment"));
                }
                continue;
            }
        }
        let segment = &text[..start];
        if current == 0 {
            let header = decode(segment, 0, 64)?
                .try_into()
                .map_err(|_| Error::Invalid("bad global header"))?;
            sizes = record_lengths(&header, limit, max_records)?;
            records = vec![None; sizes.len()];
            global = Some(header);
        } else {
            records[current - 1] = decode(segment, current as u32, sizes[current - 1]).ok();
        }
        if eof {
            break;
        }
        if next > sizes.len() {
            return Err(Error::Invalid("unexpected segment"));
        }
        current = next;
        text.drain(..start);
    }
    Ok(Archive {
        global: global.ok_or(Error::Invalid("missing header"))?,
        records,
    })
}
