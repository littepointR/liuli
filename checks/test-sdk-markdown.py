"""Exercise the offline source links used by the published SDK guide."""
from pathlib import Path
import runpy
import tempfile
import unittest


sdk = runpy.run_path(str(Path(__file__).with_name("package-sdk.py")))


class SdkMarkdown(unittest.TestCase):
    def test_sources_in_the_archive_and_checkout_only_references(self):
        with tempfile.TemporaryDirectory() as scratch:
            stage = Path(scratch)
            docs = stage / "docs"
            docs.mkdir()
            guide = docs / "sdk.md"
            version = sdk["VERSION"]
            vendored = f"vendor/liuli-core-{version}/src/layout.rs"
            for filename in ("liuli-widgets/examples/ime_demo.rs", "capacity-consumer/tests/projection_keys.rs", vendored):
                path = stage / filename
                path.parent.mkdir(parents=True)
                path.touch()
            (stage / "README.md").write_text("[SDK](docs/sdk.md)\n", encoding="utf8")
            guide.write_text(
                '[IME](../crates/widgets/examples/ime_demo.rs#main)\n'
                '[消费端](../checks/capacity-consumer/tests/projection_keys.rs)\n'
                '[core]: ../crates/core/src/layout.rs\n'
                '[证据](../checks/property-replay/README.md)\n'
                '~~~markdown\n[示意](missing.rs)\n~~~\n', encoding="utf8")
            sdk["prepare_sdk_markdown"](stage)
            updated = guide.read_text(encoding="utf8")
            self.assertIn("[IME](../liuli-widgets/examples/ime_demo.rs#main)", updated)
            self.assertIn("[消费端](../capacity-consumer/tests/projection_keys.rs)", updated)
            self.assertIn(f"[core]: ../{vendored}", updated)
            self.assertIn("证据（源码检出中的 `checks/property-replay/README.md`）", updated)
            self.assertIn("~~~markdown\n[示意](missing.rs)\n~~~", updated)
            self.assertFalse((stage / "checks").exists())
            sdk["prepare_sdk_markdown"](stage)
            self.assertEqual(guide.read_text(encoding="utf8"), updated)
            guide.write_text("[IME](../crates/widgets/examples/ime_demo.rs)", encoding="utf8")
            (stage / "liuli-widgets/examples/ime_demo.rs").unlink()
            with self.assertRaisesRegex(ValueError, "missing SDK file"):
                sdk["prepare_sdk_markdown"](stage)


if __name__ == "__main__":
    unittest.main()
