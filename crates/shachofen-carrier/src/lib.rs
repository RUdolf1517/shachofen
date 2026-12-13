//! Internal v2 draft. One independently framed byte segment per call.
//! The caller supplies the expected identity and length. No authentication.
#![forbid(unsafe_code)]
mod range;
use cozy_chess::util::{display_san_move, parse_san_move};
use range::Range;
use shachofen_core::{Error, rules::Rules};
use std::io::Write;

pub const MAX_SEGMENT: usize = (1 << 20) + 56;

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Stats {
    pub games: usize,
    pub moves: usize,
}

fn check(len: usize) -> Result<(), Error> {
    if !(1..=MAX_SEGMENT).contains(&len) {
        return Err(Error::Invalid("invalid segment length"));
    }
    Ok(())
}

fn tags(segment: u32, game: usize) -> String {
    format!("[Shachofen \"2\"]\n[Segment \"{segment}\"]\n[Seq \"{game}\"]\n[Result \"*\"]")
}

/// Write one segment, starting with game zero. Discard output on error.
pub fn encode(input: &[u8], segment: u32, mut out: impl Write) -> Result<Stats, Error> {
    check(input.len())?;
    let mut range = Range::new(input, input.len());
    let mut stats = Stats::default();
    let mut rules = Rules::default();
    while !range.done() {
        writeln!(out, "{}\n", tags(segment, stats.games))?;
        let mut ply = 0usize;
        loop {
            let moves = rules.sorted();
            if rules.terminal(&moves) {
                break;
            }
            let rank = range.select(moves.len());
            range.advance(rank, moves.len(), input, |_| {})?;
            let mv = moves[rank];
            if ply & 1 == 0 {
                write!(out, "{}. ", ply / 2 + 1)?;
            }
            write!(
                out,
                "{}{}",
                display_san_move(&rules.board, mv),
                if ply % 10 == 9 { "\n" } else { " " }
            )?;
            stats.moves += 1;
            ply += 1;
            rules.push(mv)?;
            if range.done() {
                break;
            }
        }
        writeln!(out, "*\n")?;
        stats.games += 1;
        rules.reset();
    }
    range.finish()?;
    Ok(stats)
}

/// Read the restricted draft PGN emitted by encode. The expected length comes
/// from the enclosing record layout, never from untrusted PGN metadata.
pub fn decode(pgn: &str, segment: u32, len: usize) -> Result<Vec<u8>, Error> {
    let (bytes, rest) = decode_prefix(pgn, segment, len)?;
    if !rest.is_empty() {
        return Err(Error::Invalid("trailing games"));
    }
    Ok(bytes)
}

/// Decode exactly one segment and leave the following games untouched.
/// Use decode for the final segment to reject trailing input.
pub fn decode_prefix(mut pgn: &str, segment: u32, len: usize) -> Result<(Vec<u8>, &str), Error> {
    check(len)?;
    let mut range = Range::new(&[], len);
    let mut out = Vec::with_capacity(len);
    let mut rules = Rules::default();
    let mut game = 0;
    while !range.done() {
        let (header, rest) = pgn
            .split_once("\n\n")
            .ok_or(Error::Invalid("missing tags"))?;
        let (text, rest) = rest
            .split_once("\n\n")
            .ok_or(Error::Invalid("missing game terminator"))?;
        pgn = rest;
        if header != tags(segment, game) {
            return Err(Error::Invalid("unexpected game tags"));
        }
        let mut tokens = text.split_ascii_whitespace();
        let mut ply = 0usize;
        loop {
            let token = tokens.next().ok_or(Error::Invalid("missing result"))?;
            let moves = rules.sorted();
            let end = range.done() || rules.terminal(&moves);
            if token == "*" {
                if !end || tokens.next().is_some() {
                    return Err(Error::Invalid("unexpected game end"));
                }
                break;
            }
            if end {
                return Err(Error::Invalid("extra move"));
            }
            let san = if ply & 1 == 0 {
                if token.len() > 12 || token != format!("{}.", ply / 2 + 1) {
                    return Err(Error::Invalid("bad move number"));
                }
                tokens.next().ok_or(Error::Invalid("missing white move"))?
            } else {
                token
            };
            if !san.is_ascii() || san.len() > 12 {
                return Err(Error::Invalid("bad SAN"));
            }
            let mv =
                parse_san_move(&rules.board, san).map_err(|_| Error::Invalid("illegal move"))?;
            let rank = moves
                .iter()
                .position(|&m| m == mv)
                .ok_or(Error::Invalid("illegal move"))?;
            if display_san_move(&rules.board, mv).to_string() != san {
                return Err(Error::Invalid("noncanonical SAN"));
            }
            range.advance(rank, moves.len(), &[], |b| out.push(b))?;
            rules.push(mv)?;
            ply += 1;
        }
        game += 1;
        rules.reset();
    }
    range.finish()?;
    Ok((out, pgn))
}
pub mod archive;
