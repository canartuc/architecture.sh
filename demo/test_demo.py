import unittest
from demo import Demo

class Study(unittest.TestCase):
    def setUp(self):
        self.d=Demo()
    def press(self,keys):
        for k in keys: self.d.key(k)
    def test_denied(self):
        self.press('c\naY'.replace('Y','n')+' Y')
        self.assertEqual(self.d.lead.cli,'Codex')
        self.assertFalse(self.d.ready())
        self.assertEqual(self.d.done,set())
    def test_assign(self):
        self.press('\njjcme')
        a=self.d.parts[1].agents[0]
        self.assertEqual((a.cli,a.model,a.effort),('Codex','demo-fast','low'))
        self.assertIn('Change summary',' '.join(self.d.plan()))
    def test_waves(self):
        self.press('\naY')
        for wave in [[(0,0)],[(1,0),(2,0)],[(1,0)],[(1,0),(2,0)],[(1,1)],[(3,0)],[(3,1)],[]]:
            if self.d.question_open:
                self.assertEqual(self.d.ready(),[(2,0)])
                self.press('\nmain\n!')
            self.assertEqual(self.d.ready(),wave)
            self.press(' ')
        self.assertEqual(self.d.mode,'Final review')
        self.assertEqual(len(self.d.done),6)
    def test_stale(self):
        self.press('\naY')
        self.d.parts[3].agents[0].effort='high'
        self.assertFalse(self.d.ready())
    def test_peer_question(self):
        self.press('M ')
        self.assertFalse(self.d.thread)
        self.press('\naY  ')
        self.assertTrue(self.d.waiting)
        self.assertIn('Codex / Assembly → Claude / Summary',self.d.thread)
        self.assertFalse((2,0) in self.d.ready())
        self.press(' ')
        self.assertFalse(self.d.waiting)
        self.assertIn('Claude / Summary → Codex / Assembly',self.d.thread)
        self.assertIn((2,0),self.d.ready())
        self.press('Mr')
        self.assertFalse(self.d.thread)
    def test_reset(self):
        self.press('\naY  r')
        self.assertIsNone(self.d.approved)
        self.assertFalse(self.d.done)
if __name__=='__main__': unittest.main()
