"""Exercise the negative policy paths entirely offline."""
import datetime as dt
import io
import json
import runpy
import subprocess
import sys
import unittest
from unittest.mock import patch

verify = runpy.run_path("scripts/dependency-age.py")["verify"]


class Policy(unittest.TestCase):
    def test_age_checksum_and_yank(self):
        package = dict(name="example", version="1", checksum="ok",
                       source="registry+https://github.com/rust-lang/crates.io-index")
        now = dt.datetime.now(dt.timezone.utc)
        for hours, checksum, yanked in [(49, "ok", False), (47, "ok", False),
                                        (49, "bad", False), (49, "ok", True)]:
            entry = dict(vers="1", cksum=checksum, yanked=yanked,
                         pubtime=(now - dt.timedelta(hours=hours)).isoformat())
            with patch("urllib.request.urlopen", return_value=io.StringIO(json.dumps(entry))):
                if hours >= 48 and checksum == "ok" and not yanked:
                    verify(package)
                else:
                    with self.assertRaises(ValueError):
                        verify(package)
        with self.assertRaises(ValueError):
            verify(dict(package, source="git+example"))

    def test_build_targets(self):
        for kind in ["custom-build", "proc-macro"]:
            metadata = dict(packages=[dict(name="example", version="1", id="example",
                                           targets=[dict(kind=[kind])])])
            result = subprocess.run([sys.executable, "scripts/build-policy.py"],
                                    input=json.dumps(metadata), text=True, capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("Review build-time code", result.stderr)


if __name__ == "__main__":
    unittest.main()
