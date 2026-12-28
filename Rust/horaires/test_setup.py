"""Simulations hors Windows sans droits sur le système ni création de tâches."""
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('hook', Path(__file__).parent / 'paquet' / 'setup.py')
hook = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hook)
ALWAYS = {'schema': 1, 'mode': 'always', 'windows': []}
SLOT = {'days': [1, 2, 5], 'start': '22:10', 'end': '03:25'}
WINDOWS = dict(ALWAYS, mode='windows', windows=[SLOT])


class Local(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        home = Path(tmp.name)
        self.destination = home / 'WAPTEXT-Horaires'
        self.src = home / 'src'
        self.src.mkdir()
        (self.src / hook.ENGINE).write_bytes(b'local')
        self.plan(WINDOWS)
        self.mode = 'delayed-auto'
        self.running = False
        self.jobs = {}
        self.reject = False
        self.record = []
        p = patch.multiple(hook, create=True, basedir=str(self.src), root=lambda:self.destination,
                           ENGINE_SHA256=hashlib.sha256(b'local').hexdigest(),
                           secure_directory=lambda p:p.mkdir(), verify_acl=hook.plain,
                           start_mode=lambda:self.mode, invoke=self.invoke)
        p.start()
        self.addCleanup(p.stop)

    def plan(self, data):
        (self.src / hook.CONFIG).write_text(json.dumps(data),encoding='utf-8')

    def invoke(self, name, *args, **kw):
        self.record.append((name,args))
        if name == 'sc.exe':
            self.assertEqual(args[1], 'waptservice')
            self.assertIn(args[0], ('config', 'start', 'query'))
            if args[0] == 'config':
                self.assertIn(args[3], ('demand','auto','delayed-auto'))
                self.mode = args[3]
            elif args[0] == 'start':
                self.running = True
            return b' TYPE : 10 WIN32_OWN_PROCESS\r\n ETAT : 4 EN COURS\r\n'
        self.assertEqual(name,'schtasks.exe')
        self.assertEqual(args[1:3],('/TN',hook.TASK))
        if args[0] == '/Query':
            return self.jobs.get(hook.TASK)
        if args[0] == '/Delete':
            del self.jobs[hook.TASK]
        else:
            self.assertEqual(args[0],'/Create')
            self.assertNotIn('/F',args)
            self.assertFalse(self.jobs)
            if self.reject:
                self.reject=False
                raise RuntimeError('Refus simulé')
            self.jobs[hook.TASK] = Path(args[4]).read_bytes()

    def test_cycle(self):
        hook.install()
        hook.install()
        self.assertEqual(self.mode,'demand')
        self.assertEqual(len(self.jobs),1)
        task = self.jobs[hook.TASK].decode('utf-16')
        for s in ('<Interval>PT1M', '<BootTrigger>', '<EventTrigger>', 'Power-Troubleshooter',
                  'IgnoreNew', 'S-1-5-18', '--tick', '<Hidden>false'):
            self.assertIn(s,task)
        self.plan(ALWAYS)
        hook.install()
        self.assertEqual(self.mode,'auto')
        self.assertTrue(self.running)
        self.running=False
        hook.uninstall()
        hook.uninstall()
        self.assertTrue(self.running)
        self.assertFalse(self.jobs)
        self.assertFalse(self.destination.exists())
        self.assertEqual(self.mode,'delayed-auto')

    def test_conflit(self):
        other = hook.xml(self.destination).decode('utf-16').replace('--tick','--autre').encode('utf-16')
        self.jobs[hook.TASK] = other
        with self.assertRaises(RuntimeError):
            hook.install()
        self.assertEqual(self.jobs[hook.TASK],other)
        self.assertFalse(self.destination.exists())

    def test_annulation(self):
        self.reject=True
        with self.assertRaises(RuntimeError):
            hook.install()
        self.assertFalse(self.destination.exists())
        self.assertFalse(self.jobs)
        self.assertEqual(self.mode,'delayed-auto')
        hook.install()
        self.plan(ALWAYS)
        self.reject=True
        with self.assertRaises(RuntimeError):
            hook.install()
        self.assertTrue(hook.task(self.destination))
        self.assertEqual(self.mode,'demand')
        self.assertEqual(json.loads((self.destination/hook.CONFIG).read_text()), WINDOWS)

    def test_tache_remplacee_et_fichier_tiers(self):
        hook.install()
        original = self.jobs[hook.TASK]
        self.jobs[hook.TASK] = original.decode('utf-16').replace('--tick','--autre').encode('utf-16')
        with self.assertRaises(RuntimeError):
            hook.uninstall()
        self.assertIn(hook.TASK,self.jobs)
        self.assertTrue((self.destination/hook.ENGINE).exists())
        self.jobs[hook.TASK] = original
        other = self.destination / 'externe.txt'
        other.write_bytes(b'conserver')
        hook.uninstall()
        self.assertEqual(other.read_bytes(),b'conserver')

    def test_repli_automatique_si_la_tache_ne_peut_etre_retablie(self):
        hook.install()
        self.plan(ALWAYS)
        with patch.object(hook, 'register', side_effect=RuntimeError('Refus durable')):
            with self.assertRaises(RuntimeError):
                hook.install()
        self.assertFalse(self.jobs)
        self.assertEqual(self.mode,'auto')
        self.assertTrue(self.running)
        hook.uninstall()
        self.assertEqual(self.mode,'delayed-auto')

    def test_non_conforme(self):
        for p in (dict(ALWAYS, schema=True),dict(ALWAYS, mode='windows'),dict(ALWAYS, command='x'),
                  dict(WINDOWS, mode='always'),dict(WINDOWS, windows=[SLOT]*13),
                  *(dict(WINDOWS, windows=[dict(SLOT, **kw)]) for kw in
                     ({'days':[1,1]}, {'days':[True]}, {'days':[0]}, {'days':[]},
                      {'start':'03:25'}, {'end':'24:00'}, {'start':'1:00'}, {'run':1}))):
            self.plan(p)
            with self.assertRaises(RuntimeError):
                hook.install()
        self.plan(ALWAYS)
        (self.src/hook.ENGINE).write_bytes(b'corrompu')
        with self.assertRaises(RuntimeError):
            hook.install()
        self.assertFalse(self.record)

    def test_lien(self):
        try:
            self.destination.symlink_to(self.src,target_is_directory=True)
        except OSError:
            self.skipTest('Création de lien indisponible')
        with self.assertRaises(RuntimeError):
            hook.install()
        self.assertFalse(self.record)


if __name__ == '__main__':
    unittest.main()
