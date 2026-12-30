"""Vérification hors ligne des cinq points d’entrée de l’agent. Aucun EXE lancé."""
from pathlib import Path
from unittest.mock import patch
from types import SimpleNamespace
import os, tempfile, shutil, runpy

root = Path(__file__).resolve().parents[1] / 'DEMO00-WaptExternalTools'
module = runpy.run_path(str(root / 'setup.py'), init_globals={'basedir': str(root)})
state = module['install'].__globals__
binary = state['WX_MANAGER']
errors = []
seen = []
codes = {'--install': 0, '--session': 10, '--audit': 0, '--cleanup': 10, '--uninstall': 0}


def fake(args, **kw):
    exe, mode = args
    p = Path(exe)
    assert p.is_absolute() and p.name == binary and p.parent == Path(kw['cwd'])
    assert kw['shell'] is False
    if mode == '--uninstall':
        assert state['WX_TARGET'] != p.parent
    seen.append(mode)
    return SimpleNamespace(returncode=codes[mode], stdout=b'')


with tempfile.TemporaryDirectory() as tmp, patch('subprocess.run', fake), patch.dict(os.environ, {'LOCALAPPDATA': tmp}):
    target = Path(tmp) / 'WAPTEXT'
    state['WX_TARGET'] = target
    shutil.copytree(root / 'pack/WAPTEXT',target)
    assert module['install']() is None
    assert module['audit']() == 'OK'
    codes['--audit'] = 11
    assert module['audit']() == 'WARNING'
    assert module['session_setup']() == 'RETRY'
    cache = Path(tmp) / 'DEMO00-WaptExternalTools' / 'Retrait-3.5-19'
    cache.mkdir(parents=True)
    shutil.copyfile(target / binary, cache / binary)
    marker = target / '.waptext-managed.json'
    marker.touch()
    assert module['session_cleanup']() is None
    marker.unlink()
    assert module['session_cleanup']() == 'RETRY'
    assert module['uninstall']() is None
    (target / binary).write_bytes(b'alteration de test')
    assert module['audit']() == 'ERROR'
    try:
        module['uninstall']()
    except RuntimeError as err:
        assert 'modifié' in str(err)
    else:
        raise AssertionError('Exécutable modifié admis')
    assert seen == ['--install', '--audit', '--audit', '--session', '--cleanup', '--uninstall']
print('Cinq points d’entrée et rejet des modifications vérifiés hors ligne.')

