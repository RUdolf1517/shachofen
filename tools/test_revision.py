"""Exercise the CLI build script in tiny offline Cargo projects."""
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


def git(root, *args):
    return subprocess.check_output(
        ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
         "-c", "commit.gpgsign=false", *args], cwd=root, text=True).strip()


def displayed(root):
    return subprocess.check_output(
        ["cargo", "run", "--quiet", "--offline"], cwd=root / "crates/cli", text=True).strip()


class Revision(unittest.TestCase):
    def test_revision(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            src = root / "src"
            cli = src / "crates/cli"
            (cli / "src").mkdir(parents=True)
            shutil.copy(Path(__file__).resolve().parents[1] / "crates/shachofen-cli/build.rs", cli)
            (cli / "Cargo.toml").write_text('[package]\nname="probe"\nversion="0.1.0"\nedition="2024"\n')
            (cli / "src/main.rs").write_text('fn main(){println!("{}",env!("REV"));}')
            git(src, "init", "-q")
            git(src, "add", "crates")
            git(src, "commit", "-qm", "initial")
            clone = root / "clone"
            git(root, "clone", "-q", str(src), str(clone))
            linked = root / "linked"
            git(clone, "worktree", "add", "-q", "-b", "fixture", str(linked))
            for checkout in (clone, linked):
                before = git(checkout, "rev-parse", "--short", "HEAD")
                self.assertEqual(displayed(checkout), before)
                git(checkout, "commit", "--allow-empty", "-qm", "advance")
                after = git(checkout, "rev-parse", "--short", "HEAD")
                self.assertNotEqual(before, after)
                self.assertEqual(displayed(checkout), after)
            for export in (root / "export", clone / "nested"):
                shutil.copytree(src / "crates", export / "crates")
                self.assertEqual(displayed(export), "unknown")


if __name__ == "__main__":
    unittest.main()
