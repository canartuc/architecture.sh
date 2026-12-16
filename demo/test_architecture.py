import unittest
from architecture import Style
from demo import Demo, dashboard

class Architecture(unittest.TestCase):
    def setUp(self):
        self.d = Demo()

    def press(self, keys):
        for k in keys:
            self.assertTrue(self.d.key(k))

    def render(self, width, height):
        grid = [[' ']*width for _ in range(height)]
        def put(y,x,text,style=0):
            self.assertTrue(0 <= y < height and 0 <= x and x+len(text)<width, (x,y,text,width))
            for n,ch in enumerate(text,x):
                self.assertEqual(grid[y][n],' ',(n,y,text))
                grid[y][n] = ch
        dashboard(self.d,put,width,height,Style(*range(7)))
        return '\n'.join(''.join(row) for row in grid)

    def test_map_throughout(self):
        for keys in ('','\n','2','a','Y','  ',' ','\nmain\n!','    '):
            self.press(keys)
            for w,h in [(80,24),(113,28),(114,29),(120,36),(180,50)]:
                with self.subTest(w=w,h=h,mode=self.d.mode):
                    screen = self.render(w,h)
                    for part in self.d.parts:
                        self.assertIn(part.name,screen)
                    for item in ('Markdown summary','Git snapshot','REVIEW.md','verifies links','sections','▶','▼','▲'):
                        self.assertIn(item,screen)
                    if self.d.waiting:
                        self.assertIn('Awaiting reply',screen)
                    if self.d.mode=='Final review':
                        self.assertIn('Ready for human review',screen)
        self.assertEqual(self.d.mode,'Final review')

    def test_distinct_work_order(self):
        self.press('\n2o')
        screen=self.render(80,24)
        self.assertNotIn('Markdown summary',screen)
        self.assertIn('┤',screen)
        self.assertIn('├',screen)
        self.assertIn('║  Change summary',screen)
        self.assertIn('Prerequisites   Brief template',screen)
        self.press('p')
        self.assertIn('## Architecture',self.render(80,24))
        self.press('g')
        self.assertIn('Markdown summary',self.render(80,24))
        self.assertEqual(self.d.sel,2)
        self.assertFalse(self.d.approved)

    def test_switch_views_during_run(self):
        self.press('\n3aY  o')
        self.assertIn('Awaiting reply',self.render(120,36))
        self.press('M')
        self.assertIn('Where should I list',self.render(120,36))
        self.press(' b')
        self.assertTrue(self.d.waiting)
        self.assertIn('Markdown summary',self.render(120,36))

    def test_digits_from_launch(self):
        for key, link in zip('1234', ('┃','━diff━','━commit━','┃')):
            self.press(key)
            self.assertEqual(self.d.mode,'Setup')
            self.assertEqual(self.d.rows[self.d.sel][0],int(key)-1)
            for w,h in [(80,24),(120,36),(180,50)]:
                screen=self.render(w,h)
                self.assertIn('╔══ '+key+' ═',screen)
                self.assertIn(link,screen)
                self.assertIn('# '+self.d.parts[int(key)-1].name,screen)
        self.press('0')
        self.assertNotIn('╔',self.render(80,24))
        self.assertFalse(self.d.approved)

    def test_jump_from_plan_brief_confirm_and_messages(self):
        self.press('v')
        self.assertIn('## Evidence',self.render(120,36))
        self.press('2p3')
        self.assertIn('╔══ 3',self.render(120,36))
        self.press('\na4')
        self.assertEqual(self.d.mode,'Confirm')
        self.assertFalse(self.d.approved)
        self.press('Y  1')
        self.assertFalse(self.d.messages)
        self.assertTrue(self.d.waiting)
        self.assertIn('╔══ 1',self.render(80,24))

    def test_prompts(self):
        for w,h in [(80,24),(120,36),(180,50)]:
            screen=self.render(w,h)
            self.assertIn('Claude Code  ·  Markdown review brief  /  Architect',screen)
            self.assertEqual(screen.count('Press / to prompt'),1)
            self.assertNotIn('[X] Codex',screen)
        self.press('2/qraY!1234\nnext')
        self.assertEqual(self.d.mode,'Setup')
        self.assertEqual(self.d.sel,2)
        self.assertEqual(self.d.dock.session(self.d).messages,['qraY!1234'])
        self.assertIn('Claude Code  ·  2 Change summary  /  Build',self.render(80,24))
        self.press(['KEY_DOWN'])
        self.assertEqual(self.d.sel,3)
        self.assertIn('Codex  ·  2 Change summary  /  Review',self.render(80,24))
        self.assertEqual(self.d.dock.session(self.d).draft,'')
        self.press('check this\n')
        self.assertIn('check this',self.render(80,24))
        self.press('\x1b3')
        self.assertIn('Codex  ·  3 Brief assembly  /  Build',self.render(120,36))
        self.assertFalse(self.d.dock.session(self.d).messages)
        self.press('2')
        self.assertEqual(self.d.dock.session(self.d).draft,'next')
        self.assertNotIn('check this',self.render(120,36))
        self.press('c')
        self.assertEqual(self.d.dock.session(self.d).draft,'')
        self.assertIn('Codex  ·  2 Change summary  /  Build',self.render(120,36))
        self.press('c')
        self.assertEqual(self.d.dock.session(self.d).draft,'next')
        self.assertFalse(self.d.approved)

    def test_inbox_and_scoped_pause(self):
        self.press('\naY   ')
        self.assertTrue(self.d.question_open)
        self.assertEqual(self.d.ready(),[(2,0)])
        self.assertIn('Needs your answer',self.render(80,24))
        self.press('Cmain\n\x1bXyes\n\x1b   ')
        self.assertTrue(self.d.question_open)
        self.assertFalse(self.d.ready())
        self.assertEqual(self.d.mode,'Running')
        self.assertIn((2,0),self.d.done)
        self.assertNotIn((1,0),self.d.done)
        self.press('!')
        self.assertIn('Questions for you',self.render(80,24))
        self.press('\n\nmain\x1b')
        self.assertTrue(self.d.question_open)
        self.assertIn('Draft saved',self.render(80,24))
        self.press('\n')
        self.assertIn('main▏',self.render(80,24))
        self.press('\n')
        self.assertEqual(self.d.answer,'main')
        self.assertEqual(self.d.ready(),[(1,0)])
        self.assertIn('Answered',self.render(80,24))
        self.press('!    ')
        self.assertEqual(self.d.mode,'Final review')
        self.press('!')
        self.assertIn('You → Claude   main',self.render(120,36))

    def test_reversed_question(self):
        self.press('2c\naY   !')
        self.assertIn('Codex   /   Change summary',self.render(120,36))
        self.press('\nrelease\n')
        self.assertIn('You → Codex',self.render(120,36))
