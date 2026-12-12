"""Regression tests for CI's no-tests and isolated Simulator failure modes."""

import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts/ci" / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RESULTS = load("github-test-results")
SIMULATOR = load("github-simulator")


class TestResults(unittest.TestCase):
    def test_junit_rejects_empty_failed_and_all_skipped(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)
            for content in ["<testsuite/>", '<testsuite><testcase><failure/></testcase></testsuite>',
                            '<testsuite><testcase><skipped/></testcase></testsuite>']:
                (path / "TEST.xml").write_text(content)
                with self.assertRaises(ValueError):
                    RESULTS.junit_counts(path)
            (path / "TEST.xml").write_text('<testsuites><testsuite><testcase/></testsuite></testsuites>')
            self.assertEqual(RESULTS.junit_counts(path), 1)

    def test_xctest_requires_actual_success(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "summary.json"
            for value in [{}, {"passedTests": 0}, {"passedTests": 1, "failedTests": 1},
                          {"passedTests": 1, "result": "Failed"}]:
                path.write_text(json.dumps(value))
                with self.assertRaises(ValueError):
                    RESULTS.xctest_counts(path)
            path.write_text(json.dumps({"passedTests": 2, "failedTests": 0, "result": "Passed"}))
            self.assertEqual(RESULTS.xctest_counts(path), 2)


class SimulatorSelection(unittest.TestCase):
    def test_uses_available_runtime_and_numeric_version_order(self):
        def runtime(version, available=True):
            return {"identifier": "com.apple.CoreSimulator.SimRuntime.iOS-" + version,
                    "version": version, "isAvailable": available}
        result = SIMULATOR.select_runtime([runtime("18.9"), runtime("18.10"), runtime("27.0", False)], "iOS")
        self.assertEqual(result["version"], "18.10")
        with self.assertRaises(ValueError):
            SIMULATOR.select_runtime([runtime("18.0")], "tvOS")

    def test_device_must_match_runtime_and_requested_family(self):
        devices = [{"name": "iPhone 16", "identifier": "phone"}, {"name": "iPad (A16)", "identifier": "pad"}]
        runtime = {"name": "iOS fixture", "supportedDeviceTypes": [devices[1]]}
        with self.assertRaises(ValueError):
            SIMULATOR.select_device_type(devices, runtime, "iPhone")
        self.assertEqual(SIMULATOR.select_device_type(devices, runtime, "iPad")["identifier"], "pad")


if __name__ == "__main__":
    unittest.main()
