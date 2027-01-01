"""Recette synthétique hors ligne. Lancer python3 -B Tests/test_verifier_portable.py."""

import contextlib
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import warnings
import zipfile


spec = importlib.util.spec_from_file_location(
    "portable_check", Path(__file__).with_name("verifier-portable.py")
)
verifier = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verifier)


def report():
    measures = [
        {
            "label": label,
            "command": command,
            "median_us": 24.5,
            "p95_us": 47,
            "samples_us": list(range(50)),
        }
        for label, command in verifier.CASES
    ]
    outputs = [
        {"text": f"{label} · médiane 0.025 ms · p95 0.047 ms"} for label, _ in verifier.CASES
    ]
    data = {
        "version": "3.5.34",
        "os": "windows",
        "arch": "x86_64",
        "debug": False,
        "rows": 2844,
        "source": "demo",
        "warmups": 5,
        "runs": 50,
        "measures": measures,
        "outputs": outputs,
    }
    return {"ok": True, "error": None, "data": data}


class PortableTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="exemple-masque-")
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.path = self.root / verifier.NAME
        self.sha = self.root / "SHA256.txt"
        self.manifest = self.root / "manifest.json"
        self.web = self.root / "DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html"
        self.web.parent.mkdir(parents=True)
        self.web.touch()
        self.parts = {}
        for name, source in verifier.public_files(self.root).items():
            source.parent.mkdir(parents=True, exist_ok=True)
            source.write_bytes(name.encode() + b"\n")
            self.parts[name] = name.encode() + b"\r\n"
        self.parts["WAPTEXT.portable"] = b"WAPTEXT-Portable-1\n"
        # Aucun exécutable réel, et aucune dépendance au chargeur de Microsoft.
        header = b"MZ" + bytes(58) + b"\x40\0\0\0PE\0\0\x64\x86"
        self.parts.update(dict.fromkeys(verifier.EXE, header))
        loader = b"chargeur de test"
        self.parts.update(dict.fromkeys(verifier.DLL, loader))
        mock_loader = patch.object(verifier, "LOADER_HASH", hashlib.sha256(loader).hexdigest())
        mock_loader.start()
        self.addCleanup(mock_loader.stop)
        self.parts.update(dict.fromkeys(verifier.REPORTS, json.dumps(report()).encode()))
        self.assertEqual(len(self.parts), 34)
        guide = (
            '<!DOCTYPE html>\n<meta name="waptext" content="3.5-34">'
            '<meta http-equiv="Content-Security-Policy" '
            "content=\"default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\">"
            '<a href="index.html">Sommaire</a><footer>WAPTEXT 3.5-34 · guides du 01/01/2027</footer>'
        ).encode()
        self.parts.update(dict.fromkeys(verifier.GUIDES, guide))
        self.assertEqual(set(self.parts), verifier.EXPECTED)
        self.manifest.write_text(
            json.dumps({k: hashlib.sha256(self.parts[k]).hexdigest() for k in verifier.MANIFEST}),
            encoding="ascii",
        )

    def write_with_checksum(self, raw):
        self.path.write_bytes(raw)
        digest = hashlib.sha256(raw).hexdigest()
        self.sha.write_bytes(f"{digest}  {verifier.NAME}\n".encode("ascii"))

    def archive(self, extra=None):
        output = io.BytesIO()
        with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in self.parts.items():
                z.writestr(name, data)
            if extra is not None:
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore", UserWarning)
                    z.writestr(extra, b"exemple-masque")
        self.write_with_checksum(output.getvalue())

    def run_check(self, expected=1, *args):
        before = set(self.root.rglob("*"))
        output = io.StringIO()
        with contextlib.redirect_stderr(output), contextlib.redirect_stdout(output):
            status = verifier.main([str(self.path), "--sources", str(self.root), *map(str, args)])
        self.assertEqual(before, set(self.root.rglob("*")))
        self.assertEqual(status, expected)
        self.assertNotIn("exemple-masque", output.getvalue())
        self.assertNotIn("Traceback", output.getvalue())
        return output.getvalue()

    def test_valid_with_and_without_generated_interface(self):
        self.archive()
        self.assertEqual(self.run_check(0, "--manifest", self.manifest).count("p95"), 9)
        self.web.unlink()
        self.assertIn("comparaison HTML omise", self.run_check(0))

    def test_guides_without_scripts_or_external_links(self):
        name = "Aide/index.html"
        guide = self.parts[name]
        for extra in (
            b"<script></script>", b'<a href="https://exemple.invalid/">Lien</a>',
            b'<a href="ailleurs.html">Lien</a>', b"<ScRiPt></ScRiPt>",
            b"<a HREF='ailleurs.html'>Lien</a>", b"<p ONCLICK = 'renvoi()'>Texte</p>",
            b"<meta http-equiv=refresh content=0>", b"<a href=index.html href=autre.html>Lien</a>",
        ):
            self.parts[name] = guide + extra
            self.archive()
            self.assertIn("Guide non conforme", self.run_check())

    def test_checksum_missing_wrong_name_wrong_digest_or_multiple_records(self):
        self.archive()
        valid = self.sha.read_bytes()
        self.sha.unlink()
        self.run_check()
        for bad in (valid.replace(b"3.5-34", b"3.5-33"), b"0" * 64 + valid[64:], valid + valid):
            self.sha.write_bytes(bad)
            self.run_check()

    def test_unexpected_configuration_duplicate_or_unsafe_member(self):
        for name in (
            "WAPTEXT-Master.json",
            "WAPTEXT-Master-20261231-235959.json",
            "Config/exemple-masque.ini",
            "WAPTEXT.exe",
            "../exemple-masque",
            "/exemple-masque",
            "C:\\exemple-masque",
        ):
            self.archive(extra=name)
            self.run_check()
        self.parts.pop("Config/README.md")
        self.archive()
        self.run_check()
        self.archive(extra="../exemple-masque")
        self.run_check()

    def test_wrong_marker_executable_loader_and_modified_public_files(self):
        for name in (
            "WAPTEXT.portable",
            *verifier.EXE,
            *verifier.DLL,
            verifier.WEB,
            "Config/Exemples/parametres.txt",
            "Banc/Recettes/01-bilan-parc.wx",
        ):
            with self.subTest(member=name), patch.dict(self.parts, {name: b"exemple-masque"}):
                self.archive()
                self.run_check()

    def test_manifest_not_from_same_build(self):
        self.archive()
        self.manifest.write_bytes(b"{}")
        self.run_check(1, "--manifest", self.manifest)

    def test_zip_corrupt_or_unexpected_trailing_data(self):
        self.archive()
        raw = self.path.read_bytes()
        for bad in (raw[:55], raw + b"exemple-masque", b"exemple-masque" + raw):
            self.write_with_checksum(bad)
            self.run_check()
        corrupt = bytearray(raw)
        directory = corrupt.index(b"PK\x01\x02")
        corrupt[directory + 16] ^= 1  # CRC central modifié avant le recalcul du SHA.
        self.write_with_checksum(corrupt)
        self.run_check()
        corrupt[14] ^= 1  # Les deux en-têtes concordent, mais le contenu ne correspond pas au CRC.
        self.write_with_checksum(corrupt)
        self.run_check()

    def test_duplicate_json_key_and_unknown_arguments_do_not_expose_values(self):
        body = self.parts[verifier.REPORTS[0]]
        self.parts[verifier.REPORTS[0]] = b'{"ok":"exemple-masque",' + body[1:]
        self.archive()
        self.run_check()
        output = io.StringIO()
        with contextlib.redirect_stderr(output), self.assertRaises(SystemExit) as result:
            verifier.main(["--exemple-masque"])
        self.assertEqual(result.exception.code, 2)
        self.assertNotIn("exemple-masque", output.getvalue())

    def test_all_reports_checked_including_results_and_sample_types(self):
        for index, name in enumerate(verifier.REPORTS):
            for key, value in (
                ("median_us", 24),
                ("p95_us", 46),
                ("samples_us", [0] * 49),
                ("samples_us", [False, *range(1, 50)]),
                ("samples_us", [1, 0, *range(2, 50)]),
                ("samples_us", [-1, *range(1, 50)]),
                ("label", "exemple-masque"),
            ):
                with self.subTest(report=index, field=key):
                    data = report()
                    data["data"]["measures"][index][key] = value
                    with patch.dict(self.parts, {name: json.dumps(data).encode()}):
                        self.archive()
                        self.run_check()
        for key, value in (
            ("source", "exemple-masque"),
            ("version", "3.5.22"),
            ("debug", 0),
            ("outputs", []),
            ("unknown", "exemple-masque"),
        ):
            data = report()
            data["data"][key] = value
            self.parts[verifier.REPORTS[1]] = json.dumps(data).encode()
            self.archive()
            self.run_check()


if __name__ == "__main__":
    unittest.main()
