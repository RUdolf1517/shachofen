use std::{path::Path, process::Command};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .current_dir("../..")
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let value = text.trim_end_matches(['\r', '\n']);
    (!value.contains(['\r', '\n'])).then(|| value.to_owned())
}

fn revision() -> Option<String> {
    // An unpacked archive can live inside an unrelated checkout.
    let root = Path::new("../..").canonicalize().ok()?;
    if !root.join(".git").exists() || !git(&["rev-parse", "--show-prefix"])?.is_empty() {
        return None;
    }
    // Linked worktrees keep HEAD and branch refs in different directories.
    let watch = |name: &str| -> Option<()> {
        let path = root.join(git(&["rev-parse", "--git-path", name])?);
        println!("cargo:rerun-if-changed={}", path.display());
        Some(())
    };
    watch("HEAD")?;
    if let Some(reference) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch(&reference)?;
    }
    let rev = git(&["rev-parse", "--short", "HEAD"])?;
    (!rev.is_empty() && rev.bytes().all(|b| b.is_ascii_hexdigit())).then_some(rev)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!(
        "cargo:rustc-env=REV={}",
        revision().as_deref().unwrap_or("unknown")
    );
}
