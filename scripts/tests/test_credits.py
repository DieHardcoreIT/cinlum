#!/usr/bin/env python3
"""Keep release credits independent of Cargo cache versus vendor layout."""

import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock


SCRIPT = Path(__file__).resolve().parents[1] / "credits.py"
SPEC = importlib.util.spec_from_file_location("cinlum_credits", SCRIPT)
CREDITS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CREDITS)


class CreditsSourceLayoutTests(unittest.TestCase):
    def test_lockfile_checksums_are_identical_with_and_without_vendor_metadata(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            licenses = root / "licenses"
            licenses.mkdir()
            (licenses / "upstream-sources.json").write_text("[]\n")
            (licenses / "credits-header.md").write_text("# Fixture credits\n")
            source = "registry+https://github.com/rust-lang/crates.io-index"
            checksum = "a" * 64
            (root / "Cargo.lock").write_text(
                'version = 4\n\n[[package]]\nname = "example"\nversion = "1.0.0"\n'
                f'source = "{source}"\nchecksum = "{checksum}"\n'
            )
            dependency = root / "dependency"
            dependency.mkdir()
            (dependency / "LICENSE").write_bytes(b"Copyright upstream\r\nMIT license fixture\r\n")
            package = {
                "id": "example@1.0.0", "name": "example", "version": "1.0.0",
                "license": "MIT", "source": source,
                "manifest_path": str(dependency / "Cargo.toml"),
            }
            metadata = json.dumps({"workspace_members": [], "packages": [package]})
            with mock.patch.object(CREDITS, "ROOT", root), \
                    mock.patch.object(CREDITS, "LICENSES", licenses), \
                    mock.patch.object(CREDITS, "verify_static_inputs"), \
                    mock.patch.object(CREDITS.subprocess, "check_output", return_value=metadata):
                cached, _ = CREDITS.generate()
                (dependency / ".cargo-checksum.json").write_text(
                    json.dumps({"package": checksum, "files": {}})
                )
                vendored, _ = CREDITS.generate()
            self.assertEqual(cached, vendored)
            inventory = json.loads(cached[Path("licenses/rust-dependencies.json")])
            self.assertEqual(inventory["packages"][0]["source_checksum"], checksum)


if __name__ == "__main__":
    unittest.main()
