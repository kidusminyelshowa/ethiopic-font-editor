"""Hohe scripting API.

Scripts run in your own Python and talk to the open project through this
module. Changes are applied when the script finishes without an error.

    from hohe import font
    for g in font.glyphs():
        print(g.char, g.advance)
    ha = font.drawing("base:ha")
    ha.advance += 10
    ha.save()
"""

import json
import sys

_MARK = "\x1eHOHE "
_out = sys.stdout


def _call(op, **args):
    _out.write(_MARK + json.dumps({"op": op, "args": args}) + "\n")
    _out.flush()
    line = sys.stdin.readline()
    if not line:
        raise RuntimeError("Hohe closed the connection")
    reply = json.loads(line)
    if "error" in reply:
        raise HoheError(reply["error"])
    return reply.get("ok")


class HoheError(Exception):
    """Something the project refused, in plain words."""


class Drawing:
    """A base, symbol, alteration or component: its contours and advance.

    Contours are lists of dicts as the .kid file stores them:
    {"id": 0, "part": "stem", "points": [{"id": 0, "kind": "line", "pos": {"x": 60, "y": 0}}, ...]}
    """

    def __init__(self, key, data):
        self.key = key
        self.contours = data["contours"]
        self.advance = data.get("advance")

    def points(self):
        """Every point of every contour, to move in place."""
        for c in self.contours:
            for p in c["points"]:
                yield p["pos"]

    def save(self):
        _call("set_drawing", target=self.key, contours=self.contours)
        if self.advance is not None:
            _call("set_advance", target=self.key, advance=self.advance)

    def __repr__(self):
        return f"<Drawing {self.key}: {len(self.contours)} contours>"


class Glyph:
    """One character as it exports: a fidel or a symbol."""

    def __init__(self, data):
        self.char = data["char"]
        self.target = data["target"]
        self.advance = data["advance"]
        self.lsb = data["lsb"]
        self.rsb = data["rsb"]

    def __repr__(self):
        return f"<Glyph {self.char} {self.target}>"


class Font:
    @property
    def info(self):
        """Family name, units per em, Pa-top and Pa-bottom."""
        return _call("info")

    def glyphs(self):
        """Every drawn base (as its first-order fidel) and symbol."""
        return [Glyph(g) for g in _call("glyphs")]

    def drawings(self, kind="base"):
        """Ids of the bases, symbols, alterations or components."""
        return _call("list", kind=kind)

    def drawing(self, key):
        """A drawing by key, like "base:ha" or "symbol:uni1361"."""
        return Drawing(key, _call("get_drawing", target=key))

    @property
    def selection(self):
        """Keys of what is selected or open in the app."""
        return _call("selection")

    @property
    def kerning(self):
        """Pairs as [left, right, value]."""
        return _call("kerning")

    def set_kerning(self, left, right, value):
        """Set a pair; None removes it. Sides are characters or @class names."""
        _call("set_kern", left=left, right=right, value=value)

    def set_metrics(self, pa_top=None, pa_bottom=None):
        _call("set_metrics", pa_top=pa_top, pa_bottom=pa_bottom)


font = Font()


def _run(path):
    globals_ = {"__name__": "__main__", "__file__": path}
    with open(path, encoding="utf-8") as f:
        code = compile(f.read(), path, "exec")
    exec(code, globals_)
