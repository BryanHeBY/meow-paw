import copy
import hashlib
import importlib.util
from pathlib import Path
import tempfile
import unittest
import zipfile

SCRIPT = Path(__file__).resolve().parents[1] / "packaging/arch/verified-gui-artifact.py"
spec = importlib.util.spec_from_file_location("arch_gui_artifact", SCRIPT)
verify = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verify)
PAW = "a" * 40
CORE = "b" * 40
PACKAGE = f"meow-paw-0.1.0.r20.1.g{PAW[:12]}-1-aarch64.pkg.tar.zst"


class ArtifactTests(unittest.TestCase):
    def test_requires_first_party_exact_successful_producer(self):
        producer = {
            "id": 123, "head_sha": PAW, "head_branch": "main",
            "path": verify.PRODUCER, "event": "workflow_dispatch",
            "status": "completed", "conclusion": "success", "run_number": 20,
            "run_attempt": 1, "repository": {"full_name": verify.REPO, "id": 42},
            "head_repository": {"full_name": verify.REPO, "id": 42},
        }
        artifact = {
            "id": 456, "name": verify.ARTIFACT, "expired": False,
            "size_in_bytes": 468, "digest": "sha256:" + "a" * 64,
            "workflow_run": {"id": 123, "head_sha": PAW, "head_branch": "main",
                             "repository_id": 42, "head_repository_id": 42},
        }
        listing = {"total_count": 1, "artifacts": [artifact]}
        self.assertEqual(verify.attest(123, 456, producer, listing, PAW),
                         ("a" * 64, 468, (20, 1)))
        for changes in ({"head_branch": "feature"}, {"path": ".github/workflows/ci.yml"},
                        {"conclusion": "failure"}, {"head_sha": CORE},
                        {"head_repository": {"full_name": "fork/meow-paw"}}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                verify.attest(123, 456, {**producer, **changes}, listing, PAW)
        for changes in ({"id": 789}, {"digest": None}, {"expired": True},
                        {"name": "other"}, {"size_in_bytes": verify.LIMIT + 1}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                verify.attest(123, 456, producer,
                              {**listing, "artifacts": [{**artifact, **changes}]}, PAW)
        from_fork = copy.deepcopy(listing)
        from_fork["artifacts"][0]["workflow_run"]["head_repository_id"] = 43
        with self.assertRaises(ValueError):
            verify.attest(123, 456, producer, from_fork, PAW)
        with self.assertRaises(ValueError):
            verify.cli_inputs("123/../other", "456", PAW, CORE)

    def test_unpacks_only_exact_zip_bytes_and_revision_stamped_package(self):
        data = b"synthetic package bytes (not installer content)"
        sums = f"{hashlib.sha256(data).hexdigest()}  {PACKAGE}\n"
        good = {PACKAGE: data, "SHA256SUMS": sums,
                "BUILD-INFO.txt": f"paw={PAW}\ncore={CORE}\narch_rootfs_sha256={'c' * 64}\n"}
        cases = [
            ("good", good, "valid"),
            ("foreign path", {"../payload": b"test", **good}, "extra"),
            ("wrong core", {**good, "BUILD-INFO.txt": good["BUILD-INFO.txt"].replace(CORE, PAW)}, "wrong"),
            ("tampered payload", {**good, PACKAGE: b"unrelated bytes"}, "wrong"),
            ("wrong official digest", good, "digest"),
            ("other attempt", good, "attempt"),
        ]
        for name, members, mode in cases:
            with self.subTest(name=name), tempfile.TemporaryDirectory() as temp:
                out = Path(temp)
                archive = out / "source.zip"
                with zipfile.ZipFile(archive, "w") as fixture:
                    for filename, payload in members.items():
                        fixture.writestr(filename, payload)
                digest = hashlib.sha256(archive.read_bytes()).hexdigest()
                release = ("0" * 64 if mode == "digest" else digest,
                           archive.stat().st_size, (20, 2 if mode == "attempt" else 1))
                if mode == "valid":
                    self.assertEqual(verify.unpack(archive, out, release, PAW, CORE), PACKAGE)
                    self.assertEqual((out / PACKAGE).read_bytes(), data)
                else:
                    with self.assertRaises(ValueError):
                        verify.unpack(archive, out, release, PAW, CORE)


if __name__ == "__main__":
    unittest.main()
