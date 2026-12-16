import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from demo import Demo
from part_skills import custom, enabled

class PartSkills(unittest.TestCase):
    def setUp(self):
        self.d = Demo()

    def press(self, keys):
        for k in keys:
            self.assertTrue(self.d.key(k))

    def test_scoped_defaults(self):
        for p in self.d.parts:
            self.assertEqual(enabled(p), 'Release It!, Tracer Bullets')
            self.assertTrue(all(s.standard and len(s.body)>1000 for s in p.skills))
        self.press('\njjs j s')
        self.assertEqual(enabled(self.d.parts[1]), 'None')
        self.assertEqual(enabled(self.d.parts[0]), 'Release It!, Tracer Bullets')
        self.press('js')
        self.assertEqual(self.d.rows[self.d.sel][1].role,'Review')
        self.assertEqual(self.d.rows[self.d.sel][0],1)
        self.press(' \t ')
        self.assertEqual(enabled(self.d.parts[1]), 'Release It!')
        self.assertEqual(enabled(self.d.parts[2]), 'Tracer Bullets')

    def test_custom_revision(self):
        self.press('\naYbb')
        self.assertTrue(self.d.future)
        old=self.d.digest()
        self.press('s+CSV = Quote commas\n')
        self.assertFalse(self.d.future)
        self.assertNotEqual(self.d.digest(), old)
        self.assertEqual(self.d.parts[0].skills[-1].body,'Quote commas')
        self.press('saY')
        self.assertTrue(self.d.ready())
        self.d.parts[0].skills[-1].body='Changed'
        self.assertFalse(self.d.ready())

    def test_editor_controls(self):
        self.press('\nsd')
        self.assertIn('disable',self.d.editor.error)
        self.press('+release it!\n')
        self.assertIn('already',self.d.editor.error)
        self.press('\x15My check\n\n')
        self.assertTrue(self.d.editor.preview)
        self.press('bds')
        self.assertEqual(len(self.d.parts[0].skills),2)

    def test_file_and_link(self):
        with TemporaryDirectory() as root:
            file=Path(root)/'rules.md'
            file.write_text('Local rules')
            skill=custom(str(file))
            self.assertEqual(skill.body,'Local rules')
            file.write_bytes(b'a'*65537)
            with self.assertRaises(ValueError):
                custom(str(file))
        self.assertEqual(custom('https://example.com/abc/SKILL.md').name, 'abc')
        for bad in ['https://u:p@example.com/file.md','http://example.org','', 'bad\x1b']:
            with self.assertRaises(ValueError):
                custom(bad)
