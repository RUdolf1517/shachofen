//! Opt-in M5 experiment. Never infer v0 after a v2 failure.
mod compression;
mod storage;
use super::{Action, Paths, open_input, output};
use clap::Args;
use shachofen_carrier::archive;
use shachofen_v2::{
    DEFAULT_SIZE, Header,
    encrypted::{
        Credential, MAX_PASSPHRASE, MAX_PLAINTEXT as LIMIT, MAX_STORED as STORED_LIMIT, Suite,
        ecc::{Archive, Encoder, Layout, Records, Status},
    },
};
use std::{
    fs::File,
    io::{self, BufWriter, Read, Seek, Write},
    path::{Path, PathBuf},
};
use storage::Spool;
use zeroize::Zeroizing;

const MAX_RECORDS: usize = 2 * (STORED_LIMIT as usize / 4096) + 8;
const TEXT_LIMIT: u64 = 256 << 30;
const KEY: Failure = Failure(7, "missing or invalid key");
const AUTH: Failure = Failure(5, "authentication failed");
const FORMAT: Failure = Failure(3, "invalid draft v2 format");
const USAGE: Failure = Failure(2, "incompatible v2 options");
#[derive(Debug)]
pub struct Failure(pub u8, pub &'static str);
impl From<io::Error> for Failure {
    fn from(_: io::Error) -> Self {
        Self(1, "I/O error")
    }
}
type Result<T> = std::result::Result<T, Failure>;

#[derive(Args, Default, PartialEq)]
pub struct Options {
    /// Experimental v2 only. Raw 32-byte key. Losing it loses the data.
    #[arg(long, conflicts_with = "passphrase_file")]
    key_file: Option<PathBuf>,
    /// Exact passphrase bytes (including newlines). Otherwise prompt on TTY.
    #[arg(long)]
    passphrase_file: Option<PathBuf>,
    /// Parity records per eight chunks (encode only, 0 to 8).
    #[arg(long, value_parser = clap::value_parser!(u32).range(0..=8))]
    ecc: Option<u32>,
    /// Plaintext chunk size (4096 to 1048576).
    #[arg(long, value_parser = clap::value_parser!(u32).range(4096..=1048576))]
    chunk_size: Option<u32>,
    /// Encode with AES-256-GCM instead of ChaCha20-Poly1305.
    #[arg(long)]
    aes: bool,
    /// Compress with Zstd before encryption. Reveals compressed length.
    #[arg(long)]
    compress: bool,
}

impl Options {
    fn credential(&self) -> Result<Credential> {
        if let Some(path) = &self.key_file {
            return Credential::read_key(File::open(path).map_err(|_| KEY)?).map_err(|_| KEY);
        }
        let mut secret = Zeroizing::new(Vec::with_capacity(MAX_PASSPHRASE + 1));
        if let Some(path) = &self.passphrase_file {
            File::open(path)
                .map_err(|_| KEY)?
                .take(MAX_PASSPHRASE as u64 + 1)
                .read_to_end(&mut secret)
                .map_err(|_| KEY)?;
        } else {
            if !std::io::IsTerminal::is_terminal(&io::stderr()) {
                return Err(KEY);
            }
            *secret = rpassword::prompt_password("Draft v2 passphrase: ")
                .map_err(|_| KEY)?
                .into_bytes();
        }
        Credential::from_passphrase(&secret).map_err(|_| KEY)
    }
    fn encoding_flags(&self) -> bool {
        self.compress || self.aes || self.chunk_size.is_some() || self.ecc.is_some()
    }
}

fn read(path: &Path) -> Result<Archive<Spool>> {
    let mut src = io::BufReader::new(open_input(path)?.take(TEXT_LIMIT + 1));
    let a = archive::read_into(&mut src, STORED_LIMIT, MAX_RECORDS, Spool::new()?).map_err(
        |e| match e {
            shachofen_core::Error::Io(e) if e.kind() != io::ErrorKind::InvalidData => e.into(),
            _ => FORMAT,
        },
    )?;
    if src.get_ref().limit() == 0 {
        return Err(FORMAT);
    }
    Ok(a)
}
fn statuses(a: &Archive<impl Records>) -> Result<Vec<Status>> {
    a.inspect(STORED_LIMIT).map_err(|e| match e.kind() {
        io::ErrorKind::InvalidData => FORMAT,
        _ => e.into(),
    })
}

fn verify(
    a: &Archive<impl Records>,
    key: &Credential,
    mut out: impl Write,
    report: Option<&[Status]>,
) -> Result<Vec<u32>> {
    let mut frame = if a.compressed() {
        Some(storage::private_file()?)
    } else {
        None
    };
    let (dst, limit): (&mut dyn Write, u64) = match &mut frame {
        Some(file) => (file, STORED_LIMIT),
        None => (&mut out, LIMIT),
    };
    let repaired = match a.decrypt_with_repairs(dst, limit, key, Spool::new()?) {
        Ok(repaired) => repaired,
        Err(e) if e.kind() != io::ErrorKind::InvalidData => return Err(e.into()),
        Err(_) => {
            // Decode needs CRC diagnostics only on failure. Keyed inspection
            // already produced the same report before checking authentication.
            let missing = match report {
                Some(status) => status.contains(&Status::Missing),
                None => statuses(a)?.contains(&Status::Missing),
            };
            return Err(if missing {
                Failure(6, "unrecoverable missing or malformed records")
            } else {
                AUTH
            });
        }
    };
    if let Some(mut file) = frame {
        file.rewind()?;
        compression::unpack(file, out)?;
    }
    Ok(repaired)
}
fn inspect(path: &Path, opts: &Options) -> Result<()> {
    let a = read(path)?;
    report_archive(&a, opts, io::stdout().lock())
}

fn report_archive(a: &Archive<impl Records>, opts: &Options, mut out: impl Write) -> Result<()> {
    let status = statuses(a)?;
    let g = &a.global;
    let field = |i: usize| u32::from_le_bytes([g[i], g[i + 1], g[i + 2], g[i + 3]]);
    writeln!(
        out,
        "draft={:#x} cipher={} kdf={} chunk_size={} data={} group={} parity={} compression={}",
        g[4],
        g[6],
        g[7],
        field(8),
        field(12),
        field(24),
        field(28),
        if a.compressed() { "zstd" } else { "none" }
    )?;
    for (i, s) in status.iter().enumerate() {
        writeln!(out, "record={i} status={s:?}")?;
    }
    if opts.key_file.is_some() || opts.passphrase_file.is_some() {
        let repaired = verify(a, &opts.credential()?, io::sink(), Some(&status))?;
        writeln!(out, "authenticated=data repaired={repaired:?}")?;
    } else {
        writeln!(out, "authenticated=unchecked")?;
    }
    Ok(())
}
fn convert(p: &Paths, encode: bool) -> Result<()> {
    let opts = &p.draft;
    let source = opts.key_file.as_ref().or(opts.passphrase_file.as_ref());
    if let Some(path) = source.filter(|_| p.force && p.output.as_os_str() != "-") {
        let credential = path.canonicalize().map_err(|_| KEY)?;
        if p.output.try_exists()? && p.output.canonicalize()? == credential {
            return Err(Failure(2, "output would replace credential file"));
        }
    }
    let key = opts.credential()?;
    output(p, |out| {
        if encode {
            let (input, len) = if p.input.as_os_str() == "-" || opts.compress {
                compression::prepare(open_input(&p.input)?, opts.compress)?
            } else {
                let file = File::open(&p.input)?;
                let len = file.metadata()?.len();
                if len > LIMIT {
                    return Err(Failure(2, "input exceeds 1 GiB"));
                }
                (file, len)
            };
            if len > STORED_LIMIT {
                return Err(USAGE);
            }
            let h = Header::new(len, opts.chunk_size.unwrap_or(DEFAULT_SIZE)).map_err(|_| USAGE)?;
            let layout = Layout::new(8, opts.ecc.unwrap_or(2)).map_err(|_| USAGE)?;
            let suite = if opts.aes {
                Suite::Aes256Gcm
            } else {
                Suite::default()
            };
            let mut writer = BufWriter::new(out);
            let records = Encoder {
                header: h,
                suite,
                layout,
                compressed: opts.compress,
            }
            .write(input, &key, Spool::new()?, |id, bytes| {
                shachofen_carrier::encode(bytes, id, &mut writer).map_err(io::Error::other)?;
                Ok(())
            })?;
            writer.flush()?;
            if p.stats && !p.quiet {
                eprintln!("records={records}")
            }
        } else {
            let a = read(&p.input)?;
            let repaired = verify(&a, &key, out, None)?;
            if !p.quiet && (p.stats || !repaired.is_empty()) {
                eprintln!("records={} repaired={repaired:?}", a.records.count())
            }
        }
        Ok(())
    })
}
pub fn dispatch(action: &Action) -> Option<Result<()>> {
    let (format, opts) = match action {
        Action::Inspect { format, draft, .. } => (format, draft),
        Action::Encode(p) | Action::Decode { paths: p, .. } => (&p.format, &p.draft),
    };
    if format == "v0" {
        return (opts != &Options::default()).then_some(Err(USAGE));
    }
    if !matches!(format.as_str(), "auto" | "v2") {
        return Some(Err(FORMAT));
    }
    Some(match action {
        Action::Encode(p) if format == "v2" => convert(p, true),
        Action::Decode {
            paths,
            strict_v0: false,
        } if !opts.encoding_flags() => convert(paths, false),
        Action::Inspect { input, .. } if !opts.encoding_flags() => inspect(input, opts),
        _ => Err(USAGE),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Counted {
        slots: Vec<Option<Vec<u8>>>,
        loads: Cell<usize>,
        fail: bool,
    }

    impl Records for Counted {
        fn count(&self) -> usize {
            self.slots.len()
        }
        fn append(&mut self, _: Option<Vec<u8>>) -> io::Result<()> {
            unreachable!()
        }
        fn load(&self, index: usize) -> io::Result<Option<Vec<u8>>> {
            self.loads.set(self.loads.get() + 1);
            if self.fail {
                return Err(io::Error::other("private scratch detail"));
            }
            self.slots.load(index)
        }
    }

    #[test]
    fn inspection_and_decode_io_and_load_counts() {
        let bytes = vec![3; 9 * 4096];
        let key = Credential::read_key(&[7; 32][..]).unwrap();
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(&[7; 32]).unwrap();
        let opts = Options {
            key_file: Some(file.path().into()),
            ..Options::default()
        };
        let raw = shachofen_v2::encrypted::ecc::encrypt(
            bytes.as_slice(),
            Header::new(bytes.len() as u64, 4096).unwrap(),
            Suite::default(),
            &key,
            Layout::default(),
        )
        .unwrap();
        let mut a = Archive {
            global: raw.global,
            records: Counted {
                slots: raw.records,
                loads: Cell::new(0),
                fail: false,
            },
        };
        let mut report = Vec::new();
        report_archive(&a, &opts, &mut report).unwrap();
        assert!(
            String::from_utf8(report)
                .unwrap()
                .contains("authenticated=data repaired=[]")
        );
        // 9 data and 4 parity for the report, then two authenticated data passes.
        assert_eq!(a.records.loads.replace(0), 13 + 18);
        let mut out = Vec::new();
        verify(&a, &key, &mut out, None).unwrap();
        assert_eq!(out, bytes);
        assert_eq!(a.records.loads.replace(0), 18);

        for (fail, expected) in [(true, Failure(1, "I/O error")), (false, FORMAT)] {
            a.records.fail = fail;
            if !fail {
                a.global[4] = 0;
            }
            let mut out = Vec::new();
            for err in [
                report_archive(&a, &opts, &mut out).unwrap_err(),
                verify(&a, &key, &mut out, None).unwrap_err(),
            ] {
                assert_eq!((err.0, err.1), (expected.0, expected.1));
            }
            assert!(out.is_empty());
        }
    }
}
