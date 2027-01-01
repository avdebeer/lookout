"""Record the exact packages in each Lookout build artifact."""
import hashlib
from pathlib import Path
import sys

root = Path("target/installer" if sys.platform == "win32" else "dist")
patterns = {
    "win32": ["LookoutMail-Setup-*.exe"],
    "darwin": ["LookoutMail-macOS.zip"],
    "linux": ["*.deb", "*.rpm", "*.tar.gz"],
}[sys.platform]
packages = sorted(p for pattern in patterns for p in root.glob(pattern))
if not packages:
    raise SystemExit(f"No installer packages found in {root}")
with (root / "SHA256SUMS").open("w", encoding="utf-8", newline="\n") as output:
    for path in packages:
        if not path.is_file() or path.is_symlink() or path.stat().st_size == 0:
            raise SystemExit(f"Missing or invalid package {path}")
        digest = hashlib.sha256()
        with path.open("rb") as source:
            for chunk in iter(lambda: source.read(1024 * 1024), b""):
                digest.update(chunk)
        print(f"{digest.hexdigest()}  {path.name}", file=output)
