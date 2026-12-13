//! Exercise the public bit streams with both in-memory and fallible I/O.
use shachofen_core::bits::{BitReader, BitWriter};
use std::io::{self, ErrorKind, Read, Write};

fn reader(input: &mut dyn Read) -> BitReader<&mut dyn Read> {
    BitReader::new(input)
}

fn writer(output: &mut dyn Write) -> BitWriter<&mut dyn Write> {
    BitWriter::new(output)
}

#[test]
fn every_offset_width_and_value_matches_an_independent_bit_window() -> io::Result<()> {
    for offset in 0..8u8 {
        for width in 0..=8u8 {
            for value in 0..=u8::MAX {
                let mut bytes = Vec::new();
                let mut w = writer(&mut bytes);
                let prefix = (1u16 << offset) - 1;
                w.push(prefix as u8, offset)?;
                if u16::from(value) >= 1u16 << width {
                    assert_eq!(
                        w.push(value, width).unwrap_err().kind(),
                        ErrorKind::InvalidInput
                    );
                    assert_eq!(w.remaining(), 8 - offset);
                    continue;
                }
                w.push(value, width)?;
                let used = offset + width;
                w.push(0, w.remaining() % 8)?;
                let expected =
                    (u32::from((prefix << width) | u16::from(value)) << (16 - used)) as u16;
                assert_eq!(
                    bytes,
                    expected.to_be_bytes()[..usize::from(used.div_ceil(8))]
                );
                let mut input = bytes.as_slice();
                let mut r = reader(&mut input);
                assert_eq!(r.take_bits(offset)?, (prefix as u8, offset));
                assert_eq!(r.take_bits(width)?, (value, width));
                assert_eq!(r.take_bits(8)?, (0, (8 - used % 8) % 8));
                assert_eq!(r.take_bits(8)?, (0, 0));
            }
        }
    }
    Ok(())
}

#[test]
fn rejected_widths_do_not_advance_the_cursor() -> io::Result<()> {
    let mut input = &[0xab][..];
    let mut r = reader(&mut input);
    let mut out = vec![];
    let mut w = writer(&mut out);
    w.push(0xa, 4)?;
    assert_eq!(r.take_bits(4)?, (0xa, 4));
    for width in 9..=u8::MAX {
        assert_eq!(
            r.take_bits(width).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
        assert_eq!(
            w.push(0, width).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }
    assert_eq!(r.take_bits(8)?, (0xb, 4));
    w.push(0xb, 4)?;
    assert_eq!(out, [0xab]);
    Ok(())
}

#[test]
fn retries_interrupts_and_reports_io_errors() {
    struct Stream(u8);
    impl Read for Stream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0 += 1;
            match self.0 {
                1 => Err(ErrorKind::Interrupted.into()),
                2 => {
                    buf[0] = 0xad;
                    Ok(1)
                }
                _ => Err(ErrorKind::BrokenPipe.into()),
            }
        }
    }
    impl Write for Stream {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(ErrorKind::WriteZero.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut stream = Stream(0);
    let mut r = reader(&mut stream);
    assert_eq!(r.take_bits(8).unwrap(), (0xad, 8));
    assert_eq!(r.take_bits(1).unwrap_err().kind(), ErrorKind::BrokenPipe);
    assert_eq!(
        writer(&mut stream).push(0, 8).unwrap_err().kind(),
        ErrorKind::WriteZero
    );
}
