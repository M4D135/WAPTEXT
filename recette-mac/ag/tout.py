#!/usr/bin/env python3
"""tout.py <arbre> [--sans=rust,win,js,atelier,portable,chromium,python] : tous les contrôles du Mac après une réunion, dans le bon ordre.
1. page, clés répétées, syntaxe, liens, espaces  2. Rust complet et types Windows ensemble (verrous distincts)
3. suites JavaScript après Rust (banc et vues neufs), avec préparateur, ligne de commande, Python et recette Chromium.
Une suite JavaScript en échec est rejouée seule jusqu’à deux fois : « sous charge » si elle passe alors. Résumé dans $SP/tmp/<arbre>/tout.json."""
import json, os, re, subprocess as sp, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
AG = Path(__file__).resolve().parent; SP = AG.parent; A = Path(sys.argv[1]).resolve(); T = SP/'tmp'/A.name; T.mkdir(parents=True, exist_ok=True)
sans = set(next((a[7:] for a in sys.argv if a.startswith('--sans=')), '').split(',')); R = {}; faux = []
def sh(cmd, limite=5400, **k):
    t = time.time(); r = sp.run(cmd, capture_output=True, text=True, timeout=limite, **k); return r.returncode, (r.stdout + r.stderr), round(time.time() - t)
def note(cle, ok, dit):
    R[cle] = {'ok': bool(ok), 'dit': dit}; print(('ok   ' if ok else 'FAUX ') + cle + ' · ' + dit, flush=True)
    if not ok: faux.append(cle)
debut = sp.check_output(['git', '-C', A, 'rev-parse', 'HEAD'], text=True).strip()
propre = not sp.check_output(['git', '-C', A, 'status', '--porcelain'])
# 1. Rien de lourd tant que la page ne tient pas debout.
c, s, _ = sh(['python3', '-B', AG/'page.py', A]); note('page', c == 0, s.strip().split('\n')[-1][:160])
c, s, _ = sh(['node', '--expose-internals', AG/'doublons.js', A]); note('clés', c == 0 and 'aucun doublon' in s, s.strip().split('\n')[-1][:200])
mal = [p.name for p in sorted((A/'Rust/interface').glob('*.js')) if sh(['node', '--check', p])[0]]; note('syntaxe', not mal, ', '.join(mal) or 'tous les modules')
c, s, _ = sh(['python3', '-B', SP/'liens.py', A]); note('liens', c == 0 and 'corriger : 0' in s, s.strip().split('\n')[-1][:160])
c, s, _ = sh(['git', '-C', A, 'diff', '--check', 'HEAD']); note('espaces', c == 0, s.strip()[:200] or 'rien')
if faux: sys.exit('arrêt avant les suites lourdes')
def rust():
    c, s, d = sh(['bash', AG/'rust.sh', A], env={**os.environ, 'BINS': '1'}); j = (T/'rust.log').read_text(errors='replace')
    l = [tuple(map(int, m)) for m in re.findall(r'test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored', j)]
    rate = sorted(set(re.findall(r'^    ([a-z_0-9:]+)$', j, re.M))); vrais = list(rate)
    note('rust', c == 0 and len(l) >= 4 and sum(b for _, b, _ in l) == len(rate) and not vrais and not re.search(r'^error\[|^error: could not compile', j, re.M), f"{sum(a for a, _, _ in l)} réussis, {len(rate)} en échec, {d} s" + (' · ' + ', '.join(vrais[:12]) if vrais else '') + ('' if l else ' · compilation à vérifier'))
    if c:
        print('Fin des contrôles Rust',flush=True)
        for ligne in j.splitlines():
            if ligne.startswith(('error', 'test result: FAILED', 'thread ', 'assertion ', '  left:', ' right:', 'Caused by:')):
                print(ligne[:220], flush=True)
    return bool(l)
def win(): c, s, d = sh(['bash', AG/'win.sh', A]); note('types Windows', c == 0 and 'code 0' in s, f"{s.strip().splitlines()[-1]}, {d} s")
def js():
    c, s, d = sh(['bash', AG/'js.sh', A], env={**os.environ, 'JOBS': os.environ.get('JOBS', '4')}); b = (T/'js/bilan.txt').read_text().split('\n')
    ok = [x[3:] for x in b if x.startswith('ok ')]; ko = [x.split(' ', 1)[1] for x in b if x.startswith('ECHEC')]; vrais, charge = [], []
    for f in ko:
        for tentative in range(2):
            c2, msg, _ = sh(['bash', AG/'js.sh', A, f], env={**os.environ, 'JOBS': '1'})
            if c2 == 0 and msg.startswith('réussies : 1'):
                charge.append(f)
                break
        else:
            vrais.append(f)
            log = T/'js'/(f+'.log')
            if log.is_file():
                print('Échec isolé', f, flush=True)
                for line in log.read_text(errors='replace').splitlines()[:16]:
                    print(line[:200], flush=True)
    note('javascript', c == 0 and not vrais and len(ok) + len(ko) == len(set(ok + ko)) and set(ok + ko) == {x.name for x in (A/'Tests').glob('test-*.js')}, f"{len(ok)} sur {len(ok)+len(ko)}, {d} s" + (f" · sous charge : {', '.join(charge)}" if charge else '') + (f" · EN ÉCHEC : {', '.join(vrais)}" if vrais else ''))
def compil():
    if 'atelier' not in sans: c, s, d = sh(['bash', AG/'atelier.sh', A]); m = re.findall(r'(\d+) passed; (\d+) failed', s); note('préparateur', c == 0 and m and not any(int(b) for _, b in m), (f"{sum(int(a) for a, _ in m)} réussis" if m else s.strip()[-300:] or 'aucun résultat') + f", {d} s")
    if 'portable' not in sans: c, s, d = sh(['bash', AG/'portable.sh', A]); note('ligne de commande', c == 0 and 'code 0' in s and 'identiques' in s, ' · '.join(s.strip().split('\n')[-2:])[:200])
def python():
    c, s, _ = sh(['python3', '-B', A/'Tests/test_verifier_portable.py']); c2, s2, _ = sh(['python3', '-B', A/'Rust/horaires/test_setup.py'], env={**os.environ, 'TMPDIR': str(SP/'tmp')})
    note('python', c == 0 and c2 == 0, ' · '.join(x.strip().split('\n')[-1] for x in (s, s2)))
def chromium():
    c, s, d = sh(['python3', '-B', A/'Tests/recette-navigateur.py'], env={**os.environ, 'CHROME': str(AG/'chrome-sans-gpu.sh'), 'NODE_PATH': str(SP/'js/node_modules')}, limite=900); print(s.strip() if c else 'Scénarios Chromium exécutés',flush=True); note('recette Chromium', c == 0, s.strip().split('\n')[-1][:160] + f", {d} s")
with ThreadPoolExecutor(6) as f:
    p = [f.submit(x) for n, x in (('rust', rust), ('win', win)) if n not in sans]; [q.result() for q in p]
    if 'rust' not in sans and not (T/'banc.txt').exists(): sys.exit('Programme du banc non construit')
    p = [f.submit(x) for n, x in (('js', js), ('compil', compil), ('python', python), ('chromium', chromium)) if n not in sans]; [q.result() for q in p]
fin = sp.check_output(['git', '-C', A, 'rev-parse', 'HEAD'], text=True).strip()
if debut != fin: note('révision', False, 'le commit a changé pendant les essais')
complet = not any(sans)
propre = propre and not sp.check_output(['git', '-C', A, 'status', '--porcelain'])
(T/'tout.json').write_text(json.dumps({'commit': fin, 'complet': complet, 'propre': propre, 'quand': time.strftime('%F %T'), **R}, ensure_ascii=False, indent=1))
print('EN ÉCHEC : ' + ', '.join(faux) if faux else 'CONTRÔLES PARTIELS' if not complet else 'COMPLET SUR ARBRE MODIFIÉ' if not propre else 'TOUT VERT'); sys.exit(bool(faux))
