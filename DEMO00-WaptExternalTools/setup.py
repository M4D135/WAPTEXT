# -*- coding: utf-8 -*-
"""Interface de l’agent WAPT. Toute la gestion du pack est dans le binaire Rust."""
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

uninstallkey = []
WX_TARGET = Path(r'C:\WXDEMOAPP\WAPTEXT')
WX_MANAGER = 'WAPTEXT-Gestion.exe'
WX_SHA256 = '0000000000000000000000000000000000000000000000000000000000000000'


def _read(path):
    for p in (path,) + tuple(path.parents):
        if getattr(p.lstat(), 'st_file_attributes', 0) & 0x400:
            raise RuntimeError('Lien ou jonction inattendu dans le chemin du gestionnaire.')
    if not path.is_file() or path.stat().st_size > 32 * 1024 * 1024:
        raise RuntimeError('Gestionnaire WAPTEXT absent ou invalide.')
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != WX_SHA256:
        raise RuntimeError('Gestionnaire WAPTEXT modifié ou de version différente. Opération annulée.')
    return data


def _call(folder, action):
    exe = folder / WX_MANAGER
    _read(exe)
    proc = subprocess.run([str(exe), action], cwd=str(folder), stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=180,
                          creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0), shell=False)
    text = proc.stdout.decode('utf-8', errors='replace').strip()
    if text:
        print(text)
    if action == '--audit':
        return {0: 'OK', 11: 'WARNING'}.get(proc.returncode, 'ERROR')
    if proc.returncode == 10 and action in ('--session', '--cleanup'):
        return 'RETRY'
    if proc.returncode:
        raise RuntimeError('WAPTEXT %s, code %s. %s' % (action, proc.returncode, text[:600]))


def install():
    folder = Path(globals().get('basedir') or os.getcwd()).absolute() / 'pack' / 'WAPTEXT'
    return _call(folder, '--install')


def audit():
    try:
        return _call(WX_TARGET, '--audit')
    except (OSError, RuntimeError, subprocess.SubprocessError) as e:
        print(str(e))
        return 'ERROR'


def session_setup():
    return _call(WX_TARGET, '--session')


def session_cleanup():
    if (WX_TARGET / '.waptext-managed.json').exists():
        return
    folder = Path(os.environ['LOCALAPPDATA']) / 'DEMO00-WaptExternalTools' / 'Retrait-3.5-12'
    if (folder / WX_MANAGER).is_file():
        return _call(folder, '--cleanup')


def uninstall():
    if not WX_TARGET.exists():
        return
    data = _read(WX_TARGET / WX_MANAGER)
    # Le programme de retrait ne doit pas verrouiller le dossier à retirer.
    with tempfile.TemporaryDirectory(prefix='WAPTEXT-') as tmp:
        folder = Path(tmp)
        with (folder / WX_MANAGER).open('xb') as f:
            f.write(data)
        return _call(folder, '--uninstall')

