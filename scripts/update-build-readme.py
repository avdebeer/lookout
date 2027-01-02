"""Refresh only the preview metadata and versioned download instructions."""
import os
from pathlib import Path
import re
import tomllib


def update(content, version, repo, run, number, attempt, sha):
    start = "<!-- lookout-build -->"
    end = "<!-- /lookout-build -->"
    if content.count(start) != 1 or content.count(end) != 1:
        raise ValueError("Expected exactly one build block")
    before, rest = content.split(start)
    _, after = rest.split(end)
    base = f"https://github.com/{repo}"
    info = (
        f"**Latest preview build** · {version} · "
        f"[Build #{number}, attempt {attempt}]({base}/actions/runs/{run}) · "
        f"[Source `{sha[:7]}`]({base}/commit/{sha})"
    )
    out = before + start + "\n" + info + "\n" + end + after
    out = re.sub(r"(?m)^## Try the Lookout Mail [^ ]+ preview$", f"## Try the Lookout Mail {version} preview", out)
    return re.sub(r"LookoutMail-Setup-[0-9A-Za-z.+-]+\.exe", f"LookoutMail-Setup-{version}.exe", out)


if __name__ == "__main__":
    path = Path("README.md")
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    args = [os.environ["GITHUB_" + key] for key in
            ("REPOSITORY", "RUN_ID", "RUN_NUMBER", "RUN_ATTEMPT", "SHA")]
    path.write_text(update(path.read_text(), version, *args))
