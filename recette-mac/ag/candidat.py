"""Recette sans publication. Sources détachées au SHA visé, outils séparés."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess as sp
import sys
import re

# Le troisième champ fixe le nombre de suites JavaScript du candidat.
CANDIDATS = {
    '31': ('67a516ee7589c0368c7df588ce3b0ca0913602d6', '87cb8497decfaeeacf755c05185a009016bf335a', 146),
    '32': ('6d2af609eb93d079f0de10956e750a55638c07c4', 'e563810a09c945381a9955b35c9e764ebea9cc47', 150),
    '33': ('e405b3f1298504929f2e028c8700a05ab29e07a0', 'dbce8fcf488115723149aa9a4682a28ff9cc40b3', 156),
    '34': ('4060b3ad1ca3f626ee0112532b972fd46f32b801', '26f82e752b2a39d74dd2f0f9f53a8cea52f3fd63', 159),
}
HORAIRES = 'e62cd15a8ba0e5f21380debcdbdf3d1c7f7dbdc3'
OUTIL = Path(__file__).resolve().parents[1]
DONNEES = OUTIL / 'msvc'
PROGRAMME = 'Waptext-Horaires.exe'
ETAPES = ('page', 'clés', 'syntaxe', 'liens', 'espaces', 'rust', 'types Windows',
          'javascript', 'préparateur', 'ligne de commande', 'python', 'recette Chromium')

def exiger(ok, motif):
    if not ok:
        raise ValueError(motif)

def git(d, *args):
    return sp.check_output(['git', '-C', str(d), *args], text=True, encoding='utf-8').strip()

def controle(d, n):
    sha, arbre, nb = CANDIDATS[n]
    exiger(git(d, 'rev-parse', 'HEAD') == sha, 'Mauvais commit')
    exiger(git(d, 'rev-parse', 'HEAD^{tree}') == arbre, 'Mauvais arbre')
    exiger(git(d, 'rev-parse', 'HEAD:Rust/horaires') == HORAIRES, 'Source Horaires différente')
    exiger(not git(d, 'status', '--porcelain'), 'Arbre modifié')
    exiger(re.search(r'^version\s*=\s*"3\.5\.' + n + r'"\s*$', (d/'Rust/Cargo.toml').read_text(encoding='utf-8'), re.M), 'Version refusée')
    exiger(len(list((d/'Tests').glob('test-*.js'))) == nb, 'Nombre de suites inattendu')

def source(n):
    sha, arbre, _ = CANDIDATS[n]
    d = Path(os.environ['RUNNER_TEMP']) / ('c'+n)
    if not d.exists():
        git(OUTIL, 'worktree', 'add', '--detach', '--quiet', str(d), sha)
    controle(d, n)
    print(f'WAPTEXT 3.5-{n} · {sha} · arbre {arbre}', flush=True)
    return d

def empreinte(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def moteur(p):
    b = p.read_bytes()
    pe = int.from_bytes(b[60:64], 'little')
    exiger(len(b) >= 16384 and b[:2] == b'MZ' and b[pe:pe+6] == b'PE\x00\x00\x64\x86', 'Programme Windows x64 absent')
    return empreinte(p)

def installer(d):
    # L’exécutable est une donnée de test. Aucune exécution sur le Mac.
    exe = DONNEES / PROGRAMME
    cible = d/'Rust/horaires/paquet'/PROGRAMME
    shutil.copyfile(exe, cible)
    exiger(moteur(cible) == moteur(exe), 'Copie du moteur inexacte')

def identite(d, n):
    return {'version':n, 'sha':CANDIDATS[n][0], 'tree':CANDIDATS[n][1],
            'source_horaires':HORAIRES, 'moteur':moteur(d/'Rust/horaires/paquet'/PROGRAMME),
            'recette':os.environ['GITHUB_SHA'], 'execution':os.environ['GITHUB_RUN_ID']}

def windows():
    exiger(sys.platform == 'win32', 'MSVC exige le runner Windows')
    DONNEES.mkdir()
    numero = os.environ['WX_NUMERO']
    d = source(numero)
    # Les quatre sources Horaires doivent être identiques.
    h = d/'Rust/horaires'
    sp.run(['cargo','test','--locked'], cwd=h, check=True)
    sp.run(['cargo','build','--locked','--release'], cwd=h, check=True)
    shutil.copyfile(h/'target/release'/PROGRAMME, DONNEES/PROGRAMME)
    print('SHA-256 Horaires', moteur(DONNEES/PROGRAMME), flush=True)
    erreurs = []
    for n in [numero]:
        try:
            d = source(n)
            installer(d)
            sp.run([sys.executable,'-B',str(OUTIL/'ag/page.py'),str(d)], check=True)
            for args in (['--lib', '--bin', 'waptext', '--bin', 'assembler', '--bin', 'installer', '--bin', 'waptext-cli'],
                         ['--lib', '--profile', 'test']):
                sp.run(['cargo','check','--locked','--target','x86_64-pc-windows-msvc',*args], cwd=d/'Rust', check=True)
            controle(d, n)
            (DONNEES/(n+'.json')).write_text(json.dumps(identite(d, n)), encoding='utf-8')
            print('Types MSVC validés', n, flush=True)
        except (ValueError, OSError, sp.CalledProcessError) as err:
            print('Échec MSVC', n, type(err).__name__, flush=True)
            erreurs.append(n)
    exiger(not erreurs, 'Contrôles Windows en échec '+', '.join(erreurs))

def preuve(d, n):
    controle(d, n)
    preuve = json.loads((DONNEES/(n+'.json')).read_text(encoding='utf-8'))
    exiger(preuve == identite(d, n), 'Preuve MSVC incohérente')

def bilan(d, n):
    preuve(d, n)
    t = OUTIL/'tmp'/d.name
    r = json.loads((t/'tout.json').read_text(encoding='utf-8'))
    exiger(r['commit']==CANDIDATS[n][0] and r['complet'] is True and r['propre'] is True, 'Rapport incomplet')
    for cle in ETAPES:
        exiger(r[cle]['ok'] is True, 'Contrôle en échec '+cle)
    exiger((t/'rust.code').read_text().strip()=='0','Rust en échec')
    exiger((t/'atelier.code').read_text().strip()=='0','Préparateur en échec')
    exiger((t/'portable.code').read_text().strip()=='0','Contrat du CLI en échec')
    print('Recette intégrale vérifiée pour le commit', r['commit'])

if __name__ == '__main__':
    action,*args = sys.argv[1:]
    if action=='windows':
        windows()
    elif action=='source':
        installer(source(args[0]))
    elif action=='preuve':
        d = Path(args[0]).resolve()
        preuve(d, d.name[1:])
    elif action=='bilan':
        bilan(source(args[0]), args[0])
    else:
        sys.exit('Action inconnue')
