"""Recette hors ligne de la CLI copiée dans un dossier portable isolé."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile


class Failure(Exception):
    """Seul le nom du cas synthétique peut remonter dans le journal."""


def check(executable):
    with tempfile.TemporaryDirectory(prefix="wx portable ") as tmp:
        root = Path(tmp).resolve()
        app, cwd, profile = (root / name for name in ("Mon outil", "Autre dossier", "Profil"))
        for directory in (app, cwd, profile):
            directory.mkdir()
        exe = app / executable.name
        shutil.copy2(executable, exe)
        env = {k: os.environ[k] for k in ("SystemRoot", "WINDIR") if k in os.environ}
        for key in ("HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "ProgramData", "TMP", "TEMP"):
            env[key] = str(profile)
        master = app / "WAPTEXT-Master.json"
        (cwd / master.name).write_text("fichier à ignorer", encoding="utf-8")

        def verify(case, expected=None):
            result = subprocess.run([str(exe), "--json", "--config"], cwd=cwd, env=env,
                                    stdin=subprocess.DEVNULL, capture_output=True, timeout=30)
            ok = expected is not None
            if result.returncode != (0 if ok else 4):
                raise Failure(case)
            response = json.loads(result.stdout)
            if response["ok"] is not ok:
                raise Failure(case)
            if ok:
                data = response["data"]
                counts = tuple(data[k] for k in ("sites", "preprod", "widgets"))
                if data["portable"] is not True or counts != expected or any(type(v) is not int for v in counts):
                    raise Failure(case)

        site = {"label": "Campus", "town": "Exemple", "aliases": [], "code": "AA"}
        pilot = dict(site, label="Essai", code="BB", preprod=True)
        sites = {"format": "WAPTEXT-Sites-1", "places": [site]}
        old = json.dumps({"format": "WAPTEXT-Master-1", "theme": "light", "sites": sites})
        recent = json.dumps({"format": "WAPTEXT-Master-2", "sites": dict(sites, places=[site, pilot])})
        marker = app / "WAPTEXT.portable"
        marker.write_text("invalide", encoding="utf-8")
        verify("Marqueur invalide")
        marker.write_bytes(b"WAPTEXT-Portable-1\n")
        verify("Marqueur portable neuf", (0, 0, 0))
        master.write_text(old, encoding="utf-8-sig")
        verify("JSON v1", (1, 0, 0))
        master.write_text(recent, encoding="utf-8")
        verify("JSON v2", (2, 1, 0))
        pilot = dict(site, label="Essai", code="BB", siteType="preprod")
        typed = dict(sites, places=[pilot])
        master.write_text(json.dumps({"format": "WAPTEXT-Master-2", "sites": typed}), encoding="utf-8")
        verify("Type de site sans drapeau", (1, 1, 0))
        pilot["preprod"] = False
        master.write_text(json.dumps({"format": "WAPTEXT-Master-2", "sites": typed}), encoding="utf-8")
        verify("Type de site contradictoire")
        chart = {"type": "bar", "metric": "count", "period": "value", "value": "", "group": "last_seen_on", "limit": 12}
        widget = {"id": "24", "summary": False, "size": "wide", "config": chart}
        display = {"format": "WAPTEXT-affichage", "version": 1, "widgets": [widget]}
        master.write_text(json.dumps({"format": "WAPTEXT-Master-3", "appearance": display}), encoding="utf-8")
        verify("Widget v3", (0, 0, 1))
        master.unlink()
        with zipfile.ZipFile(app / "WAPTEXT-Configuration-3.5-2.zip", "w", zipfile.ZIP_DEFLATED) as z:
            z.writestr(master.name, recent)
            z.writestr("LISEZ-MOI.txt", "Exemple")
        verify("ZIP 3.5-2", (2, 1, 0))
        if master.exists() or (app / "LISEZ-MOI.txt").exists():
            raise Failure("Extraction inattendue")
        master.write_text(old, encoding="utf-8")
        verify("Priorité du JSON", (1, 0, 0))
        master.write_text("{", encoding="utf-8")
        verify("Refus sans repli")


if __name__ == "__main__":
    try:
        check(Path(sys.argv[1]).resolve(strict=True))
    except Failure as exc:
        raise SystemExit(f"Recette portable en échec ({exc}).") from None
    except Exception:
        raise SystemExit("Impossible d’exécuter la recette portable isolée.") from None
    print("CLI portable validée hors ligne. Marqueur neuf, JSON v1 à v3, ZIP 3.5-2, priorité et refus sans repli.")
