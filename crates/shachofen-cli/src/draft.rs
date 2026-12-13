//! Opt-in M5 experiment. Never infer v0 after a v2 failure.
mod compression;
mod storage;
use super::{Action, Paths, open_input, output};
use clap::Args;
use shachofen_carrier::archive;
use shachofen_v2::{
    DEFAULT_SIZE, Header,
    encrypted::{
        Credential, Suite,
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

const LIMIT: u64 = 1 << 30;
// Allow Zstd expansion on incompressible input, including framing.
const STORED_LIMIT: u64 = LIMIT + (16 << 20);
const MAX_RECORDS: usize = 2 * (STORED_LIMIT as usize / 4096) + 8;
const TEXT_LIMIT: u64 = 256 << 30;
const KEY: Failure = Failure(7, "missing or invalid key");
const AUTH: Failure = Failure(5, "authentication failed");
const FORMAT: Failure = Failure(3, "invalid draft v2 format");
const USAGE: Failure = Failure(2, "incompatible v2 options");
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
    #[arg(long)]
    ecc: Option<u32>,
    /// Plaintext chunk size (4096 to 1048576).
    #[arg(long)]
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
        let mut secret = Zeroizing::new(Vec::with_capacity(4097));
        if let Some(path) = &self.passphrase_file {
            File::open(path)
                .map_err(|_| KEY)?
                .take(4097)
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
        if !(1..=4096).contains(&secret.len()) {
            return Err(KEY);
        }
        Ok(Credential::Passphrase(std::mem::take(&mut *secret).into()))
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
fn verify(a: &Archive<Spool>, key: &Credential, mut out: impl Write) -> Result<Vec<u32>> {
    let status = a.inspect(STORED_LIMIT).map_err(|_| FORMAT)?;
    let mut frame = if a.compressed() {
        Some(tempfile::tempfile()?)
    } else {
        None
    };
    let (dst, limit): (&mut dyn Write, u64) = match &mut frame {
        Some(file) => (file, STORED_LIMIT),
        None => (&mut out, LIMIT),
    };
    let repaired = a
        .decrypt_with_repairs(dst, limit, key, Spool::new()?)
        .map_err(|e| {
            if e.kind() != io::ErrorKind::InvalidData {
                return e.into();
            }
            if status.contains(&Status::Missing) {
                Failure(6, "unrecoverable missing or malformed records")
            } else {
                AUTH
            }
        })?;
    if let Some(mut file) = frame {
        file.rewind()?;
        compression::unpack(file, out)?;
    }
    Ok(repaired)
}
fn inspect(path: &Path, opts: &Options) -> Result<()> {
    let a = read(path)?;
    let status = a.inspect(STORED_LIMIT).map_err(|_| FORMAT)?;
    let mut out = io::stdout().lock();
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
        let repaired = verify(&a, &opts.credential()?, io::sink())?;
        writeln!(out, "authenticated=data repaired={repaired:?}")?;
    } else {
        writeln!(out, "authenticated=unchecked")?;
    }
    Ok(())
}
fn convert(p: &Paths, encode: bool) -> Result<()> {
    let opts = &p.draft;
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
            let repaired = verify(&a, &key, out)?;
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
