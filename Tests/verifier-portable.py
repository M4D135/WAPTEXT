"""Contrôle hors ligne de la livraison portable Windows x64 WAPTEXT 3.5-33.

Commande à exécuter depuis le dépôt de la version avec les deux fichiers de la même publication
  python3 -B Tests/verifier-portable.py WAPTEXT-3.5-33-Portable-x64.zip SHA256.txt

Le manifeste facultatif doit provenir de la construction exacte du ZIP. Le
script ne décompresse rien sur disque, ne lance aucun binaire et ne contacte
aucun serveur. Le contrôle des fichiers autorisés exclut une configuration
ajoutée au paquet. Il ne prouve ni l'origine du SHA fourni ni l'absence de
données cachées dans les exécutables. Utilisez une source de confiance.
"""

import argparse
import hashlib
import io
import json
from pathlib import Path
from html.parser import HTMLParser
import stat
import struct
import sys
import zipfile


NAME = "WAPTEXT-3.5-33-Portable-x64.zip"
# Microsoft.Web.WebView2 1.0.3856.49 x64, identique au contrôle du workflow Windows.
LOADER_HASH = "eb5335edeaa6f2122c044e82aab2351dc8c9b4e0fe5e578c71922fb61be285e7"
EXE = {"WAPTEXT.exe", "waptext-cli.exe", "Config/WAPTEXT-Config.exe"}
DLL = {"WebView2Loader.dll", "Config/WebView2Loader.dll"}
WEB = "Web/index.html"
RESOURCES = {
    WEB,
    "Licences-Rust.txt",
    "WebView2/LICENSE.txt",
    "WebView2/NOTICE.txt",
    "wapt_tools.json",
}
# Guides du dossier Aide, même liste que Rust/src/aide.rs.
GUIDES = {
    "Aide/" + name + ".html"
    for name in (
        "index",
        "GUIDE",
        "CONSOLE",
        "RECHERCHE-ET-LIENS",
        "TABLEAU-DE-BORD",
        "SUPERVISION",
        "SUIVRE-ET-PRESENTER",
        "POSTES",
        "FICHE-DU-POSTE",
        "AGIR-SUR-LE-POSTE",
        "CONNAITRE-LE-PARC",
        "CARTE",
        "CAMPAGNES",
        "DEPLOYER",
        "SUIVI-REQUETES",
        "ANNUAIRE",
        "ANNUAIRE-AU-QUOTIDIEN",
        "COMPTES-AD",
        "APPARTENANCES-AD",
        "COPIES-AD",
        "MIGRATION-HORS-LIGNE",
        "CONFIGURATION",
        "LIGNE-DE-COMMANDE",
    )
}
MANIFEST = RESOURCES | GUIDES | {"WAPTEXT.exe", "waptext-cli.exe", "WebView2Loader.dll"}
WORKSHOP = {
    "Config/README.md",
    "Config/Exemples/cartographie.csv",
    "Config/Exemples/parametres.txt",
    "Config/Exemples/preferences.txt",
}
RECIPES = {
    "Banc/Recettes/" + name + ".wx"
    for name in (
        "01-bilan-parc",
        "02-erreurs-joignables",
        "03-erreurs-hors-ligne",
        "04-mises-a-jour",
        "05-audit-en-echec",
        "06-double-erreur",
        "07-versions-agent",
        "08-version-cible",
        "09-materiel-windows",
        "10-inventaires-manquants",
        "11-contacts-manquants",
        "12-correspondance-sites",
        "13-bilan-site",
        "14-erreurs-service",
        "15-vagues-multisites",
        "16-vagues-par-site",
    )
}
REPORTS = tuple("Banc/bench-windows-x64" + suffix + ".json" for suffix in ("", "-2", "-3"))
EXPECTED = EXE | DLL | RESOURCES | GUIDES | WORKSHOP | RECIPES | set(REPORTS) | {"WAPTEXT.portable"}
# Commandes du jeu fictif de Rust/src/terminal.rs.
CASES = (
    ("Filtre cumulatif", 'hosts.count("status","ERROR","site","VA");'),
    ("Répartition des sites", "hosts.stats site"),
    ("Plan de vagues", "waves.plan 5 50 sites"),
)
MIB = 1024 * 1024


class Failure(Exception):
    """Les diagnostics restent fixes, indépendants du contenu et des chemins."""


def check(condition, message):
    if not condition:
        raise Failure(message)


def read(path, limit):
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    check(0 < len(data) <= limit, "Fichier vide ou trop volumineux.")
    return data


def sha(data):
    return hashlib.sha256(data).hexdigest()


def unique_object(pairs):
    result = dict(pairs)
    check(len(result) == len(pairs), "Clé JSON dupliquée.")
    return result


def benchmark(raw):
    error = "Rapport du banc incohérent."
    report = json.loads(raw.decode("utf-8"), object_pairs_hook=unique_object)
    data = report["data"]
    check(report == {"ok": True, "error": None, "data": data} and report["ok"] is True, error)
    header = {
        "version": "3.5.33",
        "os": "windows",
        "arch": "x86_64",
        "debug": False,
        "rows": 2844,
        "source": "demo",
        "warmups": 5,
        "runs": 50,
    }
    check(set(data) == set(header) | {"measures", "outputs"}, error)
    check(all(type(data[k]) is type(v) and data[k] == v for k, v in header.items()), error)
    check(isinstance(data["measures"], list) and len(data["measures"]) == 3, error)
    results, outputs = [], []
    for measure, (label, command) in zip(data["measures"], CASES):
        samples = measure["samples_us"]
        check(
            isinstance(samples, list)
            and len(samples) == 50
            and all(type(t) is int and 0 <= t <= 120_000_000 for t in samples)
            and samples == sorted(samples),
            error,
        )
        median = (samples[24] + samples[25]) / 2
        p95 = samples[47]
        check(
            type(measure["median_us"]) in (int, float)
            and type(measure["p95_us"]) is int
            and measure
            == {
                "label": label,
                "command": command,
                "median_us": median,
                "p95_us": p95,
                "samples_us": samples,
            },
            error,
        )
        outputs.append(
            {"text": f"{label} · médiane {median / 1000:.3f} ms · p95 {p95 / 1000:.3f} ms"}
        )
        results.append((label, median, p95))
    check(outputs == data["outputs"], error)
    return results


def public_files(root):
    pack = root / "DEMO00-WaptExternalTools/pack/WAPTEXT"
    files = {name: pack / name for name in RESOURCES}
    if not files[WEB].exists():
        del files[WEB]
    guides = {name: pack / name for name in GUIDES}
    if any(path.exists() for path in guides.values()):
        files.update(guides)
    files.update({name: root / "Atelier" / name[len("Config/") :] for name in WORKSHOP})
    files.update({name: root / "Exemples/Recettes" / Path(name).name for name in RECIPES})
    return files


class GuideHTML(HTMLParser):
    """Accepte uniquement les éléments et attributs émis par distribution/guides.rs."""

    elements = set("html head meta title style body header main footer a nav div strong em code pre "
                   "table tr td th br hr h1 h2 h3 h4 h5 h6 blockquote p ul ol li".split())
    attrs = {"html": {"lang"}, "a": {"href"}, "nav": {"class", "aria-label"}, "div": {"class"},
             "meta": {"charset", "name", "content", "http-equiv"}}
    policy = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'"

    def __init__(self):
        super().__init__()
        self.policies = 0

    def handle_starttag(self, tag, attrs):
        info = dict(attrs)
        allowed = {"id"} if tag in {"h1", "h2", "h3", "h4", "h5", "h6"} else self.attrs.get(tag, set())
        check(tag in self.elements and len(attrs) == len(info) and info.keys() <= allowed
              and None not in info.values(), "Guide non conforme.")
        if tag == "a":
            target = info.get("href", "")
            page = target.partition("#")[0]
            check(bool(target) and (not page or "Aide/" + page in GUIDES), "Guide non conforme.")
        if tag == "meta" and "http-equiv" in info:
            check(info == {"http-equiv": "Content-Security-Policy", "content": self.policy},
                  "Guide non conforme.")
            self.policies += 1


def check_guides(blobs):
    for name in GUIDES:
        text = blobs[name].decode("utf-8")
        page = GuideHTML()
        page.feed(text)
        page.close()
        check(
            text.startswith("<!DOCTYPE html>\n")
            and text.count('<meta name="waptext" content="3.5-33">') == 1
            and page.policies == 1
            and "WAPTEXT 3.5-33 · guides du " in text,
            "Guide non conforme.",
        )


def check_directory(raw):
    # La liste de chemins ASCII a une longueur fixe. La contrôler avant
    # l’ouverture évite de charger un répertoire arbitrairement volumineux.
    size = sum(46 + len(name) for name in EXPECTED)
    trailer = struct.pack(
        "<4s4H2IH",
        b"PK\x05\x06",
        0,
        0,
        len(EXPECTED),
        len(EXPECTED),
        size,
        max(0, len(raw) - size - 22),
        0,
    )
    check(raw.endswith(trailer), "Fin du ZIP non conforme.")


def verify_layout(archive, raw):
    entries = archive.infolist()
    check(
        len(entries) == len(EXPECTED) and {e.filename for e in entries} == EXPECTED,
        "Liste de fichiers non conforme, entrée absente, inattendue ou dupliquée.",
    )
    # Le workflow utilise writestr sans commentaire, extra, préfixe ou descripteur.
    offset = 0
    for entry in sorted(entries, key=lambda e: e.header_offset):
        limit = 64 * 1024 if entry.filename in REPORTS else 32 * MIB
        check(
            entry.filename == entry.orig_filename
            and not entry.comment
            and not entry.extra
            and not entry.flag_bits
            and entry.compress_type == zipfile.ZIP_DEFLATED
            and stat.S_IFMT(entry.external_attr >> 16) in (0, stat.S_IFREG)
            and not (entry.external_attr & 0x10)
            and 0 < entry.file_size <= limit
            and entry.header_offset == offset,
            "Entrée ZIP non conforme.",
        )
        fields = struct.unpack_from("<2H4x3I2H", raw, offset + 6)
        check(
            fields
            == (
                0,
                entry.compress_type,
                entry.CRC,
                entry.compress_size,
                entry.file_size,
                len(entry.filename),
                0,
            ),
            "En-tête ZIP non conforme.",
        )
        offset += 30 + len(entry.filename) + entry.compress_size
    check(
        offset == archive.start_dir and sum(e.file_size for e in entries) <= 64 * MIB,
        "Disposition ou taille du ZIP non conforme.",
    )


def verify(path, checksum, root, manifest=None):
    raw = read(path, 48 * MIB)
    digest = sha(raw)
    expected = (digest + "  " + NAME).encode("ascii")
    check(
        read(checksum, 512) in (expected + b"\n", expected + b"\r\n"),
        "SHA-256 ou nom de livraison incorrect.",
    )
    check_directory(raw)
    files = public_files(root)
    with zipfile.ZipFile(io.BytesIO(raw)) as archive:
        verify_layout(archive, raw)
        # Chaque lecture intégrale vérifie aussi le CRC de l’entrée.
        blobs = {name: archive.read(name) for name in EXPECTED}
    check(blobs["WAPTEXT.portable"] == b"WAPTEXT-Portable-1\n", "Marqueur portable incorrect.")
    for name in EXE:
        body = blobs[name]
        offset = int.from_bytes(body[60:64], "little")
        check(
            body[:2] == b"MZ" and offset >= 64 and body[offset : offset + 6] == b"PE\0\0\x64\x86",
            "En-tête exécutable Windows x64 incorrect.",
        )
    check(all(sha(blobs[name]) == LOADER_HASH for name in DLL), "Chargeur WebView2 inattendu.")
    for name, source in files.items():
        check(
            blobs[name].replace(b"\r\n", b"\n") == read(source, 8 * MIB).replace(b"\r\n", b"\n"),
            "Ressource différente du dépôt de référence.",
        )
    if manifest is not None:
        table = json.loads(read(manifest, 16384).decode("utf-8"), object_pairs_hook=unique_object)
        check(table == {k: sha(blobs[k]) for k in MANIFEST}, "Manifeste de construction différent.")
    check_guides(blobs)
    reports = [benchmark(blobs[name]) for name in REPORTS]
    print(f"ZIP portable 3.5-33 conforme aux contrôles. {len(EXPECTED)} fichiers, {len(GUIDES)} pages d’aide, 16 recettes.")
    print(
        "Interface comparée."
        if WEB in files
        else "Interface non assemblée, comparaison HTML omise."
    )
    print("Manifeste vérifié." if manifest is not None else "Manifeste de construction non fourni.")
    for index, measures in enumerate(reports, 1):
        for label, median, p95 in measures:
            print(f"Banc {index} · {label} · médiane {median} µs · p95 {p95} µs")
    print("SHA-256", digest)


class Parser(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "Arguments incorrects. Consultez --help.\n")


def main(argv=None):
    parser = Parser(
        prog="verifier-portable.py",
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
        allow_abbrev=False,
    )
    parser.add_argument("zip", type=Path, help="ZIP portable téléchargé, sans l’extraire")
    parser.add_argument("sha256", type=Path, nargs="?", help="SHA256.txt voisin par défaut")
    parser.add_argument(
        "--sources", type=Path, help="racine du dépôt du tag, par défaut celui du script"
    )
    parser.add_argument(
        "--manifest", type=Path, help="Rust/dist-manifest.json de la construction Windows"
    )
    args = parser.parse_args(argv)
    try:
        verify(
            args.zip,
            args.sha256 or args.zip.with_name("SHA256.txt"),
            args.sources or Path(__file__).resolve().parents[1],
            args.manifest,
        )
    except Failure as error:
        print("Échec du contrôle.", error, file=sys.stderr)
        return 1
    except Exception:
        print("Échec du contrôle. Fichier illisible, absent ou mal formé.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
