use assert_cmd::{Command, cargo::cargo_bin_cmd};
use std::fs;
fn cli() -> Command {
    cargo_bin_cmd!("shachofen")
}
#[test]
fn pipe() {
    let pgn = cli()
        .args(["encode", "--quiet", "--stats", "-", "-"])
        .write_stdin([0xa5])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    cli()
        .args(["decode", "--stats", "-", "-"])
        .write_stdin(pgn)
        .assert()
        .success()
        .stdout(vec![0xa5]);
}
#[test]
fn atomic() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("result");
    fs::write(&out, b"old").unwrap();
    cli().args(["encode", "-"]).arg(&out).assert().code(1);
    for (text, code) in [
        ("1. e4 e5 2. Bh6 *", 4),
        ("1. a3", 3),
        ("[Shachofen \"2\"]\n1. a3 a5 *", 3),
        ("1. *", 3),
        ("1. a3 *", 3),
        ("", 3),
        ("[bad]\n*", 3),
    ] {
        cli()
            .args(["decode", "--force", "-"])
            .arg(&out)
            .write_stdin(text)
            .assert()
            .code(code);
        assert_eq!(fs::read(&out).unwrap(), b"old");
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
    cli()
        .args(["decode", "-f", "-"])
        .arg(&out)
        .write_stdin("1. a3 a5 *")
        .assert()
        .success();
    assert_eq!(fs::read(&out).unwrap(), [0]);
}
#[test]
fn usage() {
    cli().arg("--help").assert().success();
    cli().arg("--version").assert().success();
    cli().arg("encode").assert().code(2);
    #[cfg(not(feature = "v2-draft"))]
    cli()
        .args(["encode", "--format", "v2", "-", "-"])
        .assert()
        .code(3);
    cli()
        .args(["decode", "-", "-"])
        .write_stdin(vec![255])
        .assert()
        .code(3);
    cli()
        .args(["decode", "-", "-"])
        .write_stdin("*")
        .assert()
        .success()
        .stdout("");
}

#[cfg(unix)]
#[test]
fn non_utf8_paths_and_missing_source() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join(std::ffi::OsStr::from_bytes(b"input-\xff"));
    let out = dir.path().join("out");
    cli().arg("encode").arg(&input).arg(&out).assert().code(1);
    assert!(!out.exists());
    // APFS can reject non-UTF-8 names before the CLI runs.
    let input = match fs::write(&input, [0xff]) {
        Ok(()) => input,
        #[cfg(target_os = "macos")]
        Err(e) if matches!(e.raw_os_error(), Some(22 | 92)) => {
            let path = dir.path().join("input-♟");
            fs::write(&path, [0xff]).unwrap();
            path
        }
        Err(e) => panic!("cannot create test input: {e}"),
    };
    cli().arg("encode").arg(&input).arg(&out).assert().success();
    cli()
        .arg("decode")
        .arg(&out)
        .arg("-")
        .assert()
        .success()
        .stdout(vec![0xff]);
}

#[test]
fn inspect() {
    cli()
        .args(["inspect", "-"])
        .write_stdin("1. a3 a5 *")
        .assert()
        .success()
        .stdout("games=1 moves=2 bits=8 payload_bytes=1\n");
}

#[test]
fn rejects_bad_options_and_reports_exact_stats() {
    cli()
        .args(["encode", "--unknown", "-", "-"])
        .assert()
        .code(2);
    let pgn = "1. a3 a5 *";
    cli()
        .args(["decode", "--format", "v0", "--stats", "-", "-"])
        .write_stdin(pgn)
        .assert()
        .success()
        .stdout(vec![0])
        .stderr(format!(
            "games=1 moves=2 bytes_in={} bytes_out=1\n",
            pgn.len()
        ));
}

#[test]
fn failed_rename_preserves_destination_and_removes_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let destination = dir.path().join("existing");
    fs::create_dir(&destination).unwrap();
    let keep = destination.join("keep");
    fs::write(&keep, b"old").unwrap();
    cli()
        .args(["decode", "--force", "-"])
        .arg(&destination)
        .write_stdin("1. a3 a5 *")
        .assert()
        .code(1);
    assert_eq!(fs::read(keep).unwrap(), b"old");
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn replacing_a_link_never_writes_through_to_its_target() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("read-only");
    let link = dir.path().join("output");
    fs::write(&original, b"old").unwrap();
    let mut permissions = fs::metadata(&original).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&original, permissions).unwrap();
    std::os::unix::fs::symlink(&original, &link).unwrap();
    cli()
        .args(["decode", "-"])
        .arg(&link)
        .write_stdin("1. a3 a5 *")
        .assert()
        .code(1);
    assert!(link.is_symlink());
    cli()
        .args(["decode", "--force", "-"])
        .arg(&link)
        .write_stdin("1. a3 a5 *")
        .assert()
        .success();
    assert!(!link.is_symlink());
    assert_eq!(fs::read(link).unwrap(), [0]);
    assert_eq!(fs::read(original).unwrap(), b"old");
}

#[test]
fn late_failure_cleans_up_after_the_writer_has_flushed() {
    let dir = tempfile::tempdir().unwrap();
    let dst = dir.path().join("payload");
    let mut pgn = "1. a3 a5 *\n".repeat(258);
    pgn.push_str("1. e5 *");
    for existing in [false, true] {
        if existing {
            fs::write(&dst, b"preserve me").unwrap();
        }
        cli()
            .args(["decode", "-f", "-"])
            .arg(&dst)
            .write_stdin(pgn.as_bytes())
            .assert()
            .code(4);
        if existing {
            assert_eq!(fs::read(&dst).unwrap(), b"preserve me");
        }
        assert_eq!(
            dir.path().read_dir().unwrap().count(),
            usize::from(existing)
        );
    }
}

#[cfg(unix)]
#[test]
fn unwritable_destination_directory_leaves_no_output() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let dst = dir.path().join("payload");
    let original = fs::metadata(dir.path()).unwrap().permissions();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o500)).unwrap();
    // Privileged test users may still have write access. Exercise a
    // missing parent in that case so failure and cleanup are still checked.
    let output = match tempfile::tempfile_in(dir.path()) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => dst,
        Ok(_) => dir.path().join("missing/payload"),
        Err(e) => panic!("unexpected directory probe error: {e}"),
    };
    let result = cli()
        .args(["decode", "-"])
        .arg(&output)
        .write_stdin("1. a3 a5 *")
        .assert();
    fs::set_permissions(dir.path(), original).unwrap();
    result.code(1);
    assert!(!output.exists());
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}

#[test]
fn refuse_other_wire_versions() {
    for prefix in ["", "1. a3 a5 *\n", "[Shachofen \"0\"]\n"] {
        let pgn = format!("{prefix}[Shachofen \"2\"]\n1. a3 a5 *");
        for args in [
            &["decode", "-", "-"][..],
            &["decode", "--strict-v0", "-", "-"],
            &["inspect", "-"],
        ] {
            cli().args(args).write_stdin(pgn.clone()).assert().code(3);
        }
    }
    cli()
        .args(["decode", "-", "-"])
        .write_stdin("[Shachofen \"0\"]\n1. a3 a5 *")
        .assert()
        .success();
}
