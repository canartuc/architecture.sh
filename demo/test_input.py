"""Keyboard, terminal setup and recovery tests for the original offline study."""
import curses
from pathlib import Path
import runpy
import sys
import unittest
from unittest.mock import Mock, patch

import architecture
from demo import Demo, dashboard, ui
from part_skills import custom


class InputTests(unittest.TestCase):
    def setUp(self):
        self.app = Demo()

    def keys(self, *keys):
        for key in keys:
            self.assertTrue(self.app.key(key))

    def screen(self):
        lines = []
        dashboard(self.app, lambda y,x,s,style=0: lines.append(s), 120,36, architecture.Style(*range(7)))
        return "\n".join(lines)

    def test_questions_and_history(self):
        self.keys("o")
        self.assertIn("Both branches need", self.screen())
        self.keys("!")
        self.assertIn("No agent has asked", self.screen())
        self.keys("g", "\n","a","J")
        self.assertEqual(self.app.scroll,4)
        self.keys("K","Y"," "," "," ","\n","x","y","KEY_BACKSPACE")
        self.assertEqual(self.app.draft,"x")
        self.keys("\x15","v","1","\n","g","M")
        self.assertIn("Answered", self.screen())
        self.assertIn("v1", self.screen())

    def test_local_editor_screens(self):
        self.keys("\n","s")
        self.assertIn("2 of 2 enabled",self.screen())
        self.keys("v","J")
        self.assertEqual(self.app.editor.offset,8)
        self.assertIn("back to skills", self.screen())
        self.keys("b","+","x","KEY_BACKSPACE")
        self.assertEqual(self.app.editor.entry,"")
        self.assertIn("Add a",self.screen())
        self.keys(*("x"*513))
        self.assertIn("Too long", self.screen())
        self.keys("\x1b")
        self.assertIsNone(self.app.editor.entry)
        for text in ("./does-not-exist.md","=missing","empty ="):
            with self.assertRaises(ValueError):
                custom(text)

    def test_prompt_cursor_and_scroll(self):
        self.app.dock.focus(self.app,"missing")
        self.assertFalse(self.app.dock.active)
        self.keys("/","a","c","KEY_LEFT","b","KEY_RIGHT","KEY_BACKSPACE","KEY_LEFT","KEY_DC")
        session=self.app.dock.session(self.app)
        self.assertEqual(session.draft,"a")
        self.keys("KEY_PPAGE")
        self.assertEqual(self.app.dock.offset,3)
        self.keys("KEY_SR","KEY_SF")
        self.assertEqual(self.app.dock.offset,3)
        self.keys("KEY_NPAGE","\x15")
        self.assertEqual((self.app.dock.offset,session.draft,session.cursor),(0,"",0))

    def test_curses_resize_errors_and_entrypoint(self):
        for colors in (True,False):
            window=Mock()
            window.getmaxyx.side_effect=[(12,40),(36,120),(36,120)]
            window.addnstr.side_effect=[curses.error()]+[None]*2000
            window.get_wch.side_effect=[curses.error(), curses.KEY_RESIZE,"q"]
            with patch.object(sys,"argv",["demo.py","--question"]), \
                 patch.object(curses,"wrapper",side_effect=lambda fn: fn(window)), \
                 patch.object(curses,"curs_set",side_effect=curses.error()), \
                 patch.object(curses,"has_colors",return_value=colors), \
                 patch.object(curses,"use_default_colors",side_effect=curses.error()), \
                 patch.object(curses,"color_pair",return_value=1), \
                 patch.object(curses,"start_color"), patch.object(curses,"init_pair") as init, \
                 patch.object(curses,"keyname",return_value=b"KEY_RESIZE"):
                if colors:
                    runpy.run_path(str(Path(__file__).with_name("demo.py")),run_name="__main__")
                else:
                    ui(window)
            self.assertEqual(window.refresh.call_count,3)
            self.assertEqual(init.call_count,3 if colors else 0)
            self.assertIn("Needs your answer",str(window.addnstr.call_args_list))
