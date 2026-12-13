"""Check repository documentation links and local Markdown heading anchors."""
from pathlib import Path
import re
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]


def prose(path):
    fenced = False
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if line.lstrip().startswith(("```", "~~~")):
            fenced = not fenced
        elif not fenced:
            yield number, line


def anchors(path):
    names = set()
    for _, line in prose(path):
        if not re.match(r"^#{1,6} ", line):
            continue
        base = re.sub(r"[^\w -]", "", line.lstrip("# ").lower()).strip().replace(" ", "-")
        name, suffix = base, 0
        while name in names:
            suffix += 1
            name = f"{base}-{suffix}"
        names.add(name)
    return names


def check():
    errors = 0
    index = ROOT / "docs/README.md"
    indexed = index.read_text(encoding="utf-8")
    guides = list(index.parent.rglob("*.md"))
    for guide in guides:
        if guide != index and f"]({guide.relative_to(index.parent).as_posix()})" not in indexed:
            print(f"Missing index entry for {guide.name}")
            errors += 1
    for path in [*ROOT.glob("*.md"), *guides, ROOT / "tools/README.md",
                 ROOT / ".github/PULL_REQUEST_TEMPLATE.md"]:
        for number, line in prose(path):
            for raw in re.findall(r"\]\(([^)\s]+)\)|^\[[^]]+\]:\s+(\S+)", line):
                link = urlsplit(raw[0] or raw[1])
                if link.scheme or link.netloc:
                    continue
                target = (path.parent / unquote(link.path)).resolve() if link.path else path
                if not target.is_relative_to(ROOT) or not target.exists() or (
                    link.fragment and target.suffix == ".md"
                    and unquote(link.fragment) not in anchors(target)
                ):
                    print(f"{path.relative_to(ROOT)}:{number}: {link.geturl()}")
                    errors += 1
    return errors


if __name__ == "__main__":
    raise SystemExit(bool(check()))
