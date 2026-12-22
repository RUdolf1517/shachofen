#![cfg(feature = "v2-draft")]
use assert_cmd::{Command, cargo::cargo_bin_cmd};
use std::fs;
fn cli(mode: &str) -> Command {
    let mut c = cargo_bin_cmd!("shachofen");
    c.args([mode, "--format", "v2"]);
    c
}
#[test]
fn encrypted_pipe_and_atomic_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let key = tmp.path().join("key");
    let out = tmp.path().join("output");
    fs::write(&key, [7; 32]).unwrap();
    let payload = b"private example";
    let pgn = cli("encode")
        .arg("--key-file")
        .arg(&key)
        .args(["--ecc", "0", "-", "-"])
        .write_stdin(payload)
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(pgn.clone()).unwrap();
    assert!(!text.contains("private example"));
    let report = cli("inspect")
        .arg("-")
        .write_stdin(pgn.clone())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let report = String::from_utf8(report).unwrap();
    assert!(
        report.contains("ValidCrc")
            && report.contains("unchecked")
            && !report.contains("private example")
    );
    cli("inspect")
        .arg("--key-file")
        .arg(&key)
        .arg("-")
        .write_stdin(pgn.clone())
        .assert()
        .success();
    cargo_bin_cmd!("shachofen")
        .args(["decode", "--format", "auto", "--key-file"])
        .arg(&key)
        .args(["-", "-"])
        .write_stdin(pgn.clone())
        .assert()
        .success()
        .stdout(payload.as_slice());
    fs::write(&out, b"keep").unwrap();
    for bad in [
        text.replacen("Shachofen \"2\"", "Shachofen \"0\"", 1),
        text[..text.len() - 3].to_owned(),
        text.replacen("1. ", "1. Qh9 ", 1),
        text.repeat(2),
    ] {
        cli("decode")
            .arg("--key-file")
            .arg(&key)
            .args(["--force", "-"])
            .arg(&out)
            .write_stdin(bad)
            .assert()
            .failure()
            .stdout("");
        assert_eq!(fs::read(&out).unwrap(), b"keep");
    }
    fs::write(&key, [4; 32]).unwrap();
    cli("decode")
        .arg("--key-file")
        .arg(&key)
        .args(["-", "-"])
        .write_stdin(pgn)
        .assert()
        .code(5)
        .stdout("")
        .stderr("shachofen: authentication failed\n");
    fs::write(&key, [4; 31]).unwrap();
    cli("decode")
        .arg("--key-file")
        .arg(&key)
        .args(["-", "-"])
        .assert()
        .code(7);
    cargo_bin_cmd!("shachofen")
        .args(["encode", "--key-file"])
        .arg(&key)
        .args(["-", "-"])
        .assert()
        .code(2);
}
#[test]
fn aes_recovers_lost_data_segment() {
    let tmp = tempfile::tempdir().unwrap();
    let key = tmp.path().join("key");
    fs::write(&key, [6; 32]).unwrap();
    let pgn = cli("encode")
        .arg("--key-file")
        .arg(&key)
        .args(["--aes", "--chunk-size", "4096", "--ecc", "1", "-", "-"])
        .write_stdin("abc")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(pgn).unwrap();
    let start = |i| {
        text.find(&format!("[Shachofen \"2\"]\n[Segment \"{i}\"]"))
            .unwrap()
    };
    let header = &text[..start(1)];
    let damaged = format!("{header}{}", &text[start(2)..]);
    cli("decode")
        .arg("--key-file")
        .arg(&key)
        .args(["-", "-"])
        .write_stdin(damaged)
        .assert()
        .success()
        .stdout("abc")
        .stderr("records=2 repaired=[0]\n");
    cli("decode")
        .arg("--key-file")
        .arg(&key)
        .args(["-", "-"])
        .write_stdin(header)
        .assert()
        .code(6)
        .stdout("");
}

#[test]
fn passphrase_file_preserves_newline_and_empty_payload() {
    let dir = tempfile::tempdir().unwrap();
    let pass = dir.path().join("pass");
    let input = dir.path().join("input");
    let pgn = dir.path().join("archive");
    fs::write(&pass, b"synthetic\n").unwrap();
    fs::write(&input, b"").unwrap();
    cli("encode")
        .args(["--ecc", "0", "--passphrase-file"])
        .arg(&pass)
        .arg(&input)
        .arg(&pgn)
        .assert()
        .success();
    cli("decode")
        .arg("--passphrase-file")
        .arg(&pass)
        .arg(&pgn)
        .arg("-")
        .assert()
        .success()
        .stdout("");
    fs::write(&pass, b"synthetic").unwrap();
    cli("decode")
        .arg("--passphrase-file")
        .arg(&pass)
        .arg(&pgn)
        .arg("-")
        .assert()
        .code(5)
        .stdout("");
}

#[test]
fn compressed_pipe_above_old_limit() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("key");
    fs::write(&key, [42; 32]).unwrap();
    let data = vec![17; 9 * 1024 * 1024 + 1];
    let pgn = cli("encode")
        .args(["--compress", "--ecc", "0", "--key-file"])
        .arg(&key)
        .args(["-", "-"])
        .write_stdin(data.clone())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(pgn.len() < 65536);
    let meta = cli("inspect")
        .arg("-")
        .write_stdin(pgn.clone())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(
        String::from_utf8(meta)
            .unwrap()
            .contains("compression=zstd")
    );
    cli("decode")
        .arg("--key-file")
        .arg(&key)
        .args(["-", "-"])
        .write_stdin(pgn)
        .assert()
        .success()
        .stdout(data);
    cli("decode")
        .args(["--compress", "-", "-"])
        .assert()
        .code(2);
}

#[test]
fn invalid_passphrase_file_does_not_replace_output() {
    let dir = tempfile::tempdir().unwrap();
    let pass = dir.path().join("credential");
    let dest = dir.path().join("existing");
    fs::write(&dest, b"preserve").unwrap();
    for size in [0, 4097] {
        fs::write(&pass, vec![b'Q'; size]).unwrap();
        cli("encode")
            .args(["--force", "--passphrase-file"])
            .arg(&pass)
            .arg("-")
            .arg(&dest)
            .write_stdin("synthetic")
            .assert()
            .code(7)
            .stdout("")
            .stderr("shachofen: missing or invalid key\n");
        assert_eq!(fs::read(&dest).unwrap(), b"preserve");
    }
}

#[test]
fn recovered_file_is_private_and_scratch_is_cleaned() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().join("scratch");
    fs::create_dir(&scratch).unwrap();
    let key = dir.path().join("key");
    let dest = dir.path().join("output");
    fs::write(&key, [8; 32]).unwrap();
    let archive = cli("encode")
        .env("TMPDIR", &scratch)
        .env("TEMP", &scratch)
        .env("TMP", &scratch)
        .args([
            "--compress",
            "--chunk-size",
            "4096",
            "--ecc",
            "0",
            "--key-file",
        ])
        .arg(&key)
        .args(["-", "-"])
        .write_stdin("synthetic")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
    for value in [7, 8] {
        fs::write(&key, [value; 32]).unwrap();
        cli("decode")
            .env("TMPDIR", &scratch)
            .env("TEMP", &scratch)
            .env("TMP", &scratch)
            .arg("--key-file")
            .arg(&key)
            .arg("-")
            .arg(&dest)
            .write_stdin(archive.clone())
            .assert()
            .code(if value == 8 { 0 } else { 5 })
            .stdout("");
        assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
        if value == 7 {
            assert!(!dest.exists());
        }
    }
    assert_eq!(fs::read(&dest).unwrap(), b"synthetic");
    #[cfg(unix)]
    assert_eq!(fs::metadata(&dest).unwrap().permissions().mode() & 0o077, 0);
}

#[test]
fn short_stdout_tail() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("key");
    fs::write(&key, [9; 32]).unwrap();
    for (compressed, parity) in [(false, "0"), (true, "0"), (true, "1")] {
        let mut encode = cli("encode");
        if compressed {
            encode.arg("--compress");
        }
        let archive = encode
            .arg("--key-file")
            .arg(&key)
            .args(["--chunk-size", "4096", "--ecc", parity, "-", "-"])
            .write_stdin(b"tail")
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        if parity == "1" {
            let inspection = cli("inspect")
                .arg("--key-file")
                .arg(&key)
                .arg("-")
                .write_stdin(archive.clone())
                .assert()
                .success();
            let report = std::str::from_utf8(&inspection.get_output().stdout).unwrap();
            assert!(report.starts_with("draft=0x8a cipher=1 "));
            assert!(report.contains("parity=1 compression=zstd"));
            assert!(report.contains("authenticated=data repaired=[]"));
        }
        cli("decode")
            .arg("--key-file")
            .arg(&key)
            .args(["-", "-"])
            .write_stdin(archive.clone())
            .assert()
            .success()
            .stdout("tail");

        #[cfg(target_os = "linux")]
        {
            use std::process::Command;
            let source = dir.path().join("games");
            fs::write(&source, archive).unwrap();
            let result = Command::new(env!("CARGO_BIN_EXE_shachofen"))
                .args(["decode", "--format", "v2", "--key-file"])
                .arg(&key)
                .arg(source)
                .arg("-")
                .stdout(fs::File::create("/dev/full").unwrap())
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1));
        }
    }
}

#[test]
fn validate_ranges_before_credentials_with_open_stdin() {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("out");
    for (flag, value, code) in [
        ("--ecc", "9", 2),
        ("--chunk-size", "4095", 2),
        ("--chunk-size", "1048577", 2),
        ("--ecc", "0", 7),
        ("--ecc", "8", 7),
        ("--chunk-size", "4096", 7),
        ("--chunk-size", "1048576", 7),
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_shachofen"))
            .args(["encode", "--format", "v2", flag, value, "-"])
            .arg(&dest)
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert_eq!(status.code(), Some(code), "{flag} {value}");
                break;
            }
            if start.elapsed() > Duration::from_secs(5) {
                let _ = child.kill();
                child.wait().unwrap();
                panic!("blocked on input for {flag} {value}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!dest.exists());
    }
}

#[test]
fn force_preserves_credential_sources() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("credential");
    fs::write(&path, [7; 32]).unwrap();
    for flag in ["--key-file", "--passphrase-file"] {
        for (mode, format) in [("encode", "v2"), ("decode", "v2"), ("decode", "auto")] {
            cargo_bin_cmd!("shachofen")
                .current_dir(dir.path())
                .args([mode, "--format", format, "--force", flag])
                .arg(&path)
                .args(["-", "./credential"])
                .assert()
                .code(2);
            assert_eq!(fs::read(&path).unwrap(), [7; 32]);
        }
    }
    let other = dir.path().join("other");
    fs::write(&other, "old").unwrap();
    cli("encode")
        .args(["--force", "--ecc", "0", "--key-file"])
        .arg(&path)
        .arg("-")
        .arg(&other)
        .write_stdin("x")
        .assert()
        .success();
    assert_ne!(fs::read(other).unwrap(), b"old");
}
