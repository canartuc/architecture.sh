import unittest
from demo import Demo

class Navigation(unittest.TestCase):
    def setUp(self):
        self.d=Demo()

    def press(self, keys):
        for key in keys:
            self.assertTrue(self.d.key(key))

    def test_round_trip(self):
        d=self.d
        self.press('bb')
        states=[d.snapshot()]
        for key in 'ffY       ':
            if d.question_open:
                self.press('\nmain\n')
                states[-1]=d.past[-1]
                self.press('!')
                states.append(d.snapshot())
            self.press(key)
            states.append(d.snapshot())
        self.assertEqual(d.mode,'Final review')
        for state in reversed(states[:-1]):
            self.press(['KEY_LEFT'])
            self.assertEqual(state,d.snapshot())
        for state in states[1:]:
            self.press(['KEY_RIGHT'])
            self.assertEqual(state,d.snapshot())
        self.assertIs(d.rows[2][1],d.parts[1].agents[0])

    def test_branch(self):
        self.press('fjjmaY  bbbb')
        self.assertEqual(self.d.mode,'Review')
        self.assertEqual(self.d.sel,2)
        self.press('cfff')
        self.assertFalse(self.d.future)
        self.assertIsNone(self.d.approved)
        self.assertFalse(self.d.ready())
        self.assertEqual(self.d.mode,'Confirm')
        self.assertEqual(self.d.parts[1].agents[0].cli,'Codex')

    def test_reject_reset(self):
        self.press('ffYbnff')
        self.assertIsNone(self.d.approved)
        self.press('Y  brb')
        self.assertEqual(self.d.mode,'Setup')
        self.assertFalse(self.d.future)

    def test_message_view(self):
        self.press('ffY  Mj fb')
        self.assertTrue(self.d.thread)
        self.press('b')
        self.assertTrue(self.d.waiting)
        self.assertFalse(self.d.messages)
        self.assertEqual(self.d.sel,1)
