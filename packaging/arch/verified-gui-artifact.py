"""Attest and unpack an exact own-repository ARM package producer artifact."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import zipfile

REPO = "BryanHeBY/meow-paw"
PRODUCER = ".github/workflows/arch-arm64.yml"
ARTIFACT = "meow-paw-arch-aarch64"
LIMIT = 128 * 1024 * 1024


def require(condition, message):
    if not condition:
        raise ValueError(message)


def cli_inputs(run, artifact, paw, core):
    require(all(re.fullmatch(r"[1-9][0-9]{0,19}", n) for n in (run, artifact)),
            "invalid run/artifact ID")
    require(all(re.fullmatch(r"[0-9a-f]{40}", s) for s in (paw, core)),
            "expected full lowercase Paw and Meow SHAs")
    return int(run), int(artifact), paw, core


def attest(run, artifact, producer, listing, paw):
    require(producer["id"] == run and producer["head_sha"] == paw
            and producer["head_branch"] == "main" and producer["path"] == PRODUCER
            and producer["event"] == "workflow_dispatch"
            and producer["status"] == "completed" and producer["conclusion"] == "success"
            and producer["repository"]["full_name"] == REPO
            and producer["head_repository"]["full_name"] == REPO,
            "producer must be the successful official package workflow on exact main SHA")
    require(listing["total_count"] == 1 and len(listing["artifacts"]) == 1,
            "expected exactly one official named artifact for this run")
    meta = listing["artifacts"][0]
    origin = meta["workflow_run"]
    require(meta["id"] == artifact and meta["name"] == ARTIFACT and meta["expired"] is False
            and origin["id"] == run and origin["head_sha"] == paw
            and origin["head_branch"] == "main"
            and origin["repository_id"] == origin["head_repository_id"] == producer["repository"]["id"],
            "artifact identity or origin mismatch")
    digest = meta.get("digest") or ""
    require(re.fullmatch(r"sha256:[0-9a-f]{64}", digest)
            and 0 < meta["size_in_bytes"] <= LIMIT,
            "artifact needs an official SHA-256 digest and bounded size")
    seq = (producer["run_number"], producer["run_attempt"])
    require(all(type(i) is int and i > 0 for i in seq), "invalid producer run number or attempt")
    return digest[7:], meta["size_in_bytes"], seq


def unpack(archive, output, release_info, paw, core):
    digest, size, (number, attempt) = release_info
    require(archive.stat().st_size == size, "artifact ZIP size differs from GitHub metadata")
    with archive.open("rb") as handle:
        require(hashlib.file_digest(handle, "sha256").hexdigest() == digest,
                "artifact ZIP SHA differs from GitHub metadata")
    with zipfile.ZipFile(archive) as bundle:
        entries = bundle.infolist()
        require(len(entries) == 3 and all(
            not entry.is_dir() and (entry.external_attr >> 16) & 0o170000 in (0, stat.S_IFREG)
            and not entry.flag_bits & 1 and 0 < entry.file_size <= LIMIT
            for entry in entries
        ), "artifact must contain exactly three bounded regular files")
        names = {entry.filename for entry in entries}
        require({"BUILD-INFO.txt", "SHA256SUMS"} < names
                and len(names) == 3, "unexpected or repeated ZIP entries")
        package = (names - {"BUILD-INFO.txt", "SHA256SUMS"}).pop()
        require(re.fullmatch(
            rf"meow-paw-[0-9]+\.[0-9]+\.[0-9]+\.r{number}\.{attempt}\.g{paw[:12]}-1-aarch64\.pkg\.tar\.zst",
            package), "unexpected package name, producer attempt, SHA, or architecture")
        require(all(bundle.getinfo(n).file_size <= 1024 for n in ("BUILD-INFO.txt", "SHA256SUMS")),
                "producer metadata exceeds expected bounds")
        info = bundle.read("BUILD-INFO.txt").decode("ascii")
        require(re.fullmatch(rf"paw={paw}\ncore={core}\narch_rootfs_sha256=[0-9a-f]{{64}}\n", info),
                "Paw/core source attestation mismatch")
        sums = bundle.read("SHA256SUMS").decode("ascii")
        match = re.fullmatch(rf"([0-9a-f]{{64}})  {re.escape(package)}\n", sums)
        require(match is not None, "malformed or ambiguous SHA256SUMS")
        with bundle.open(package) as source, (output / package).open("xb") as dest:
            shutil.copyfileobj(source, dest)
        with (output / package).open("rb") as handle:
            require(hashlib.file_digest(handle, "sha256").hexdigest() == match[1],
                    "package SHA differs from producer SHA256SUMS")
        (output / "BUILD-INFO.txt").write_text(info, encoding="ascii")
        (output / "SHA256SUMS").write_text(sums, encoding="ascii")
        return package


def github(path, **options):
    return subprocess.run(["gh", "api", "--hostname", "github.com", path],
                          check=True, timeout=120, **options)


def main(args):
    run, artifact, paw, core = cli_inputs(*args[:4])
    output = Path(args[4])
    require(os.environ.get("GITHUB_REPOSITORY") == REPO, "wrong GitHub repository")
    prefix = f"repos/{REPO}/actions"
    producer = json.loads(github(f"{prefix}/runs/{run}", stdout=subprocess.PIPE).stdout)
    listing = json.loads(github(f"{prefix}/runs/{run}/artifacts?name={ARTIFACT}",
                               stdout=subprocess.PIPE).stdout)
    release_info = attest(run, artifact, producer, listing, paw)
    gitlink = json.loads(github(f"repos/{REPO}/contents/vendor/meow-rs?ref={paw}",
                               stdout=subprocess.PIPE).stdout)
    require(gitlink["sha"] == core and gitlink["path"] == "vendor/meow-rs"
            and "submodule_git_url" in gitlink, "publisher commit does not pin expected Meow")
    archive = output / "artifact.zip"
    with archive.open("xb") as dest:
        github(f"{prefix}/artifacts/{artifact}/zip", stdout=dest)
    print(unpack(archive, output, release_info, paw, core))


if __name__ == "__main__":
    require(len(sys.argv) == 6, "usage: verified-gui-artifact.py RUN ARTIFACT PAW CORE OUTPUT")
    main(sys.argv[1:])
