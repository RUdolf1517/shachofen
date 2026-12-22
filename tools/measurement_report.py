"""Save individual performance checks separately from release approval."""
import hashlib
import json
import os
import platform
import subprocess
import shutil
from pathlib import Path


def executable(name):
    path = shutil.which(name)
    if path is None:
        raise ValueError(f"executable not found: {name}")
    return Path(path).absolute()


def options(parser, default):
    parser.add_argument("--report", type=Path, default=Path(default))
    parser.add_argument("--reference", action="store_true",
                        help="assess thresholds on the documented reference machine")


def save(args, metric, samples, passed):
    reference = args.reference and not os.getenv("GITHUB_ACTIONS")
    status = ("pass" if passed else "fail") if reference else "unassessed"
    version = subprocess.check_output([args.binary, "--version"], timeout=10).decode().strip()
    report = {
        "metric": metric, "status": status, "measurements": samples,
        "binary_version": version,
        "binary_sha256": hashlib.sha256(Path(args.binary).read_bytes()).hexdigest(),
        "revision": os.getenv("GITHUB_SHA") or version.split()[-1],
        "runner": {"os": platform.system(), "release": platform.release(),
                   "arch": platform.machine(), "cpus": os.cpu_count(),
                   "image": os.getenv("ImageOS"), "run_id": os.getenv("GITHUB_RUN_ID")},
    }
    args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"{metric} threshold assessment: {status}")
    if status == "fail":
        raise SystemExit(1)
