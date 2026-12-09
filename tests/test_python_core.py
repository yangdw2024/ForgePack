import os
import sys
import tempfile
import unittest

SRC_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "src"))
if SRC_DIR not in sys.path:
    sys.path.insert(0, SRC_DIR)

from core.compressor import Compressor
from core.script_parser import ScriptParser


class TestPythonCore(unittest.TestCase):
    def test_script_parser_license_and_files(self):
        iss = (
            "[Setup]\n"
            "AppName=PyTestApp\n"
            "AppVersion=1.0\n"
            "LicenseText=Line1; semi\\nLine2\n\n"
            "[Files]\n"
            'Source: "a.txt"; DestDir: "{app}"\n'
        )
        with tempfile.NamedTemporaryFile("w", suffix=".iss", delete=False, encoding="utf-8") as tf:
            tf.write(iss)
            path = tf.name
        try:
            parser = ScriptParser()
            parser.parse_file(path)
            cfg = parser.get_setup_config()
            self.assertEqual(cfg["AppName"], "PyTestApp")
            self.assertEqual(cfg["LicenseText"], "Line1; semi\nLine2")
            self.assertEqual(len(parser.get_files()), 1)
        finally:
            if os.path.exists(path):
                os.remove(path)

    def test_compressor_zip_round_trip(self):
        with tempfile.TemporaryDirectory() as tmp:
            src_dir = os.path.join(tmp, "src")
            os.makedirs(src_dir, exist_ok=True)
            with open(os.path.join(src_dir, "sample.txt"), "w", encoding="utf-8") as f:
                f.write("hello forgepack")
            out_zip = os.path.join(tmp, "out.zip")
            comp = Compressor("zip")
            comp.compress_directory(src_dir, out_zip)
            self.assertTrue(os.path.isfile(out_zip))



    def test_extract_from_custom_blocks_zip_slip(self):
        import struct
        with tempfile.TemporaryDirectory() as tmp:
            arc = os.path.join(tmp, "evil.bin")
            comp = Compressor("zlib")
            payload = b"owned"
            import zlib
            cdata = zlib.compress(payload)
            pbytes = b"..\\evil.txt"
            idx = struct.pack("<I", len(pbytes)) + pbytes + struct.pack("<QQQ", 0, len(cdata), len(payload))
            with open(arc, "wb") as f:
                f.write(struct.pack("<II", len(idx), len(cdata)) + idx + cdata)
            with self.assertRaises(ValueError):
                comp.extract_from_custom(arc, os.path.join(tmp, "sub"))

if __name__ == "__main__":
    unittest.main()
