# -*- coding: utf-8 -*-
"""Installation locale WAPT. Le moteur Rust décide des plages horaires."""
import ctypes as ct
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import tempfile
import time
from xml.etree import ElementTree as ET
from xml.sax.saxutils import escape

uninstallkey = []
ENGINE_SHA256 = 'ENGINE_SHA256_HERE'
ENGINE = 'Waptext-Horaires.exe'
CONFIG = 'horaires.json'
STATE = 'installation.json'
TASK = r'\WAPTEXT-Horaires'
OWNER = 'local-waptext-horaires/e5176f34-3852-4455-aa6d-2f20d371703a'
DACL = 'D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)'
MODES = ('auto', 'delayed-auto', 'demand')


def require(ok, message='Configuration horaire invalide.'):
    if not ok:
        raise RuntimeError(message)


def policy(data):
    def fields(pairs):
        require(len(dict(pairs)) == len(pairs))
        return dict(pairs)
    require(len(data) <= 65536)
    p = json.loads(data.decode('utf-8-sig'), object_pairs_hook=fields)
    require(isinstance(p, dict) and set(p) == {'schema', 'mode', 'windows'})
    require(type(p['schema']) is int and p['schema'] == 1)
    w = p['windows']
    require(isinstance(w, list) and ((p['mode'] == 'always' and not w) or
            (p['mode'] == 'windows' and 1 <= len(w) <= 12)))
    for row in w:
        require(isinstance(row, dict) and set(row) == {'days', 'start', 'end'})
        days = row['days']
        require(isinstance(days, list) and 1 <= len(days) <= 7)
        require(all(type(d) is int and 1 <= d <= 7 for d in days) and len(set(days)) == len(days))
        for t in (row['start'], row['end']):
            require(isinstance(t, str) and re.fullmatch(r'(?:[01][0-9]|2[0-3]):[0-5][0-9]', t))
        require(row['start'] != row['end'])
    return 'auto' if p['mode'] == 'always' else 'demand'


def plain(path, directory=False):
    for p in (path,) + tuple(path.parents):
        s = p.lstat()
        require(not stat.S_ISLNK(s.st_mode) and not getattr(s, 'st_file_attributes', 0) & 0x400,
                'Lien ou jonction non autorisé.')
        if p == path and not directory:
            require(stat.S_ISREG(s.st_mode) and s.st_nlink == 1, 'Fichier lié ou irrégulier.')
        else:
            require(stat.S_ISDIR(s.st_mode), 'Dossier non valide.')


def read(path, maximum=65536):
    plain(path)
    with path.open('rb') as f:
        data = f.read(maximum + 1)
    require(0 < len(data) <= maximum, 'Taille de fichier non valide.')
    return data


def write(path, data):
    with tempfile.NamedTemporaryFile(dir=str(path.parent), delete=False) as f:
        temp = Path(f.name)
        try:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
            f.close()
            for attempt in range(60):
                try:
                    os.replace(str(temp), str(path))
                    break
                except PermissionError:
                    if attempt == 59:
                        raise
                    time.sleep(.5)
        finally:
            f.close()
            if temp.exists():
                temp.unlink()


def root():
    import winreg
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r'SOFTWARE\Microsoft\Windows\CurrentVersion',
                        0, winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as key:
        base = Path(winreg.QueryValueEx(key, 'ProgramFilesDir')[0])
    require(base.is_absolute() and re.fullmatch('[a-zA-Z]:', base.drive) and '%' not in str(base),
            'Program Files local indisponible.')
    plain(base, True)
    return base / 'WAPTEXT-Horaires'


def secure_directory(path):
    class SA(ct.Structure):
        _fields_ = [('size', ct.c_uint32), ('sd', ct.c_void_p), ('inherit', ct.c_int)]
    sd = ct.c_void_p()
    if not ct.windll.advapi32.ConvertStringSecurityDescriptorToSecurityDescriptorW(
            DACL, 1, ct.byref(sd), None):
        raise ct.WinError()
    try:
        if not ct.windll.kernel32.CreateDirectoryW(str(path), ct.byref(SA(ct.sizeof(SA), sd, 0))):
            raise ct.WinError()
    finally:
        ct.windll.kernel32.LocalFree(sd)


def verify_acl(path, folder):
    # Le dossier est créé avec une DACL protégée. Seuls SYSTEM et les
    # administrateurs doivent avoir des droits sur le dossier et ses fichiers.
    plain(path, folder)
    adv = ct.windll.advapi32
    sd, owner, acl, output = ct.c_void_p(), ct.c_void_p(), ct.c_void_p(), ct.c_wchar_p()
    status = adv.GetNamedSecurityInfoW(str(path), 1, 5, ct.byref(owner), None,
                                       ct.byref(acl), None, ct.byref(sd))
    if status:
        raise ct.WinError(status)
    try:
        if not adv.ConvertSecurityDescriptorToStringSecurityDescriptorW(
                sd, 1, 5, ct.byref(output), None):
            raise ct.WinError()
        text = output.value
        entries = re.findall(r'\(A;([A-Z]*);FA;;;(SY|BA)\)', text)
        require(re.fullmatch(r'O:(SY|BA)D:(?:P|AI|AR)*(?:\(A;[A-Z]*;FA;;;(?:SY|BA)\)){2}', text)
                and {sid for _, sid in entries} == {'BA', 'SY'}
                and (not folder or ('D:P' in text and all('OI' in f and 'CI' in f for f, _ in entries))),
                'Droits du dossier ou de ses fichiers inattendus. Installation interrompue.')
    finally:
        if output:
            ct.windll.kernel32.LocalFree(output)
        ct.windll.kernel32.LocalFree(sd)


def invoke(name, *args, **kw):
    buf = ct.create_unicode_buffer(32768)
    require(0 < ct.windll.kernel32.GetSystemWindowsDirectoryW(buf, len(buf)) < len(buf))
    base = Path(buf.value) / ('Sysnative' if ct.sizeof(ct.c_void_p) == 4 else 'System32')
    require(name in ('sc.exe', 'schtasks.exe'))
    p = subprocess.run([str(base / name)] + list(args), cwd=buf.value, shell=False,
                       stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                       stderr=subprocess.PIPE, timeout=40, creationflags=subprocess.CREATE_NO_WINDOW)
    if p.returncode and (p.returncode & 0xffffffff) not in kw.get('accepted', ()):
        raise RuntimeError('%s %s, code Windows %d.' % (name, args[0], p.returncode))
    return None if p.returncode else p.stdout


def start_mode():
    import winreg
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r'SYSTEM\CurrentControlSet\Services\waptservice') as key:
        start = winreg.QueryValueEx(key, 'Start')[0]
        require(start in (2, 3), 'Le service WAPT doit être en mode automatique ou manuel.')
        if start == 3:
            return 'demand'
        try:
            if winreg.QueryValueEx(key, 'DelayedAutoStart')[0]:
                return 'delayed-auto'
        except FileNotFoundError:
            pass
    return 'auto'


def service(mode, ensure_running):
    require(mode in MODES)
    if start_mode() != mode:
        invoke('sc.exe', 'config', 'waptservice', 'start=', mode)
        require(start_mode() == mode, 'Mode du service WAPT non confirmé.')
    if ensure_running:
        invoke('sc.exe', 'start', 'waptservice', accepted=(1056,))
        for _ in range(40):
            state = invoke('sc.exe', 'query', 'waptservice')
            # sc query affiche le type puis l’état numérique avant son
            # libellé localisé. SERVICE_RUNNING vaut 4 sur tout Windows.
            rows = re.findall(rb'(?m)^[ \t]+[^:\r\n]+:[ \t]+([0-9]+)\b', state)
            if len(rows) >= 2 and rows[1] == b'4':
                return
            time.sleep(.5)
        raise RuntimeError('Le démarrage du service WAPT reste à vérifier.')


def xml(folder):
    exe, work = escape(str(folder / ENGINE)), escape(str(folder))
    return ('''<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>WAPTEXT</Author><Description>%s</Description></RegistrationInfo>
<Triggers>
<TimeTrigger><Repetition><Interval>PT1M</Interval></Repetition><StartBoundary>2024-01-01T00:00:00</StartBoundary><Enabled>true</Enabled></TimeTrigger>
<BootTrigger><Enabled>true</Enabled></BootTrigger>
<EventTrigger><Enabled>true</Enabled><Subscription>&lt;QueryList&gt;&lt;Query Id="0" Path="System"&gt;&lt;Select Path="System"&gt;*[System[Provider[@Name='Microsoft-Windows-Power-Troubleshooter'] and EventID=1]]&lt;/Select&gt;&lt;/Query&gt;&lt;/QueryList&gt;</Subscription></EventTrigger>
</Triggers>
<Principals><Principal id="System"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
<StartWhenAvailable>true</StartWhenAvailable><Enabled>true</Enabled><Hidden>false</Hidden>
<ExecutionTimeLimit>PT2M</ExecutionTimeLimit></Settings>
<Actions Context="System"><Exec><Command>%s</Command><Arguments>--tick</Arguments><WorkingDirectory>%s</WorkingDirectory></Exec></Actions>
</Task>''' % (OWNER, exe, work)).encode('utf-16')


def task(folder):
    data = invoke('schtasks.exe', '/Query', '/TN', TASK, '/XML', '/HRESULT',
                  accepted=(2, 0x80070002))
    if data is None:
        return False
    if b'\0' in data:
        text = data.decode('utf-16' if data.startswith((b'\xff\xfe',b'\xfe\xff')) else 'utf-16-le')
    else:
        text = data.decode('utf-8-sig')
    doc = ET.fromstring(text.strip())
    for n in doc.iter():
        n.tag = n.tag.rsplit('}', 1)[-1]
    require(doc.findtext('RegistrationInfo/Description') == OWNER
            and len(doc.findall('Actions')) == 1 and len(doc.find('Actions')) == 1
            and doc.findtext('Actions/Exec/Command') == str(folder / ENGINE)
            and doc.findtext('Actions/Exec/Arguments') == '--tick'
            and doc.findtext('Actions/Exec/WorkingDirectory') == str(folder)
            and doc.findtext('Principals/Principal/UserId') in ('S-1-5-18', 'SYSTEM'),
            'Une tâche étrangère porte déjà ce nom. Aucune modification autorisée.')
    return True


def register(folder):
    with tempfile.NamedTemporaryFile(dir=str(folder), suffix='.xml', delete=False) as f:
        f.write(xml(folder))
    try:
        invoke('schtasks.exe', '/Create', '/TN', TASK, '/XML', f.name)
        require(task(folder), 'Tâche non confirmée.')
    finally:
        os.unlink(f.name)


def remove_task(folder):
    if task(folder):
        invoke('schtasks.exe', '/Delete', '/TN', TASK, '/F')
        require(not task(folder), 'Suppression de la tâche non confirmée.')


def installed(folder):
    try:
        folder.lstat()
    except FileNotFoundError:
        return None
    verify_acl(folder, True)
    for child in folder.iterdir():
        verify_acl(child, False)
    previous = json.loads(read(folder / STATE).decode('utf-8'))
    require(previous.get('owner') == OWNER and previous.get('original') in MODES,
            'Ce dossier ne porte pas la marque du paquet.')
    return previous['original']


def install():
    source = Path(globals().get('basedir') or os.getcwd()).absolute()
    program = read(source / ENGINE, 32 * 1024 * 1024)
    require(hashlib.sha256(program).hexdigest() == ENGINE_SHA256, 'Empreinte du moteur incorrecte.')
    data = read(source / CONFIG)
    mode = policy(data)
    folder = root()
    original = installed(folder)
    existing = task(folder)
    require(original is not None or not existing, 'Tâche existante sans installation identifiée.')
    prior = start_mode()
    saved = {}
    if original is not None:
        saved = {ENGINE: read(folder / ENGINE, 32 * 1024 * 1024), CONFIG: read(folder / CONFIG)}
    else:
        secure_directory(folder)
    changed = False
    written = []
    try:
        verify_acl(folder, True)
        if original is None:
            write(folder / STATE, json.dumps(dict(owner=OWNER, original=prior)).encode('utf-8'))
        changed = True
        if existing:
            remove_task(folder)
        for name, payload in ((ENGINE, program), (CONFIG, data)):
            if payload == saved.get(name):
                continue
            write(folder / name, payload)
            written.append(name)
            verify_acl(folder / name, False)
        register(folder)
        service(mode, mode == 'auto')
    except Exception:
        restored = False
        try:
            if changed:
                remove_task(folder)
                for name in reversed(written):
                    if name in saved:
                        write(folder / name, saved[name])
                    elif (folder / name).exists():
                        (folder / name).unlink()
                if existing:
                    register(folder)
                    restored = True
            if original is None:
                if (folder / STATE).exists():
                    (folder / STATE).unlink()
                folder.rmdir()
        finally:
            service(prior if restored or original is None else 'auto', True)
        raise


def uninstall():
    folder = root()
    original = installed(folder)
    if original is None:
        return
    remove_task(folder)
    # Un tick déjà lancé garde son fichier de configuration ouvert en lecture.
    # Attendre sa fin avant de rétablir le service et de retirer les fichiers.
    try:
        for i in range(60):
            try:
                if (folder / ENGINE).exists():
                    (folder / ENGINE).unlink()
                break
            except PermissionError:
                if i == 59:
                    raise
                time.sleep(.5)
    finally:
        service(original, True)
    for name in (CONFIG, 'horaires.log', STATE):
        if (folder / name).exists():
            (folder / name).unlink()
    if not any(folder.iterdir()):
        folder.rmdir()
