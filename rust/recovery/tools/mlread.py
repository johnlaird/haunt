"""Minimal MacLisp reader for the Haunt .mps files (ibase 10, upcasing)."""
import re

class Sym(str):
    def __repr__(self): return 'Sym(%s)' % str.__repr__(self)

class Str(str):
    """|...| symbol: case preserved."""
    def __repr__(self): return 'Str(%s)' % str.__repr__(self)

BREAK = set(' \t\r\n\f()|;\'')

def tokenize(text):
    i = 0; n = len(text)
    while i < n:
        c = text[i]
        if c in ' \t\r\n\f\x1a\x00':
            i += 1
        elif c == ';':
            while i < n and text[i] != '\n': i += 1
        elif c in '()':
            yield c; i += 1
        elif c == "'":
            yield "'"; i += 1
        elif c == '|':
            j = i + 1; buf = []
            while j < n and text[j] != '|':
                if text[j] == '/' and j + 1 < n:
                    buf.append(text[j + 1]); j += 2
                else:
                    buf.append(text[j]); j += 1
            yield Str(''.join(buf)); i = j + 1
        else:
            buf = []; esc = False
            while i < n and text[i] not in BREAK:
                if text[i] == '/' and i + 1 < n:
                    buf.append(('ESC', text[i + 1])); i += 2; esc = True
                else:
                    buf.append(text[i]); i += 1
            yield atom(buf, esc)

def atom(buf, esc):
    s = ''.join(b[1] if isinstance(b, tuple) else b for b in buf)
    if not esc:
        if re.fullmatch(r'[+-]?\d+\.?', s):
            return int(s.rstrip('.'))
        if re.fullmatch(r'[+-]?(\d+\.\d*|\.\d+|\d+)([eE][+-]?\d+)?', s) and ('.' in s or 'e' in s.lower()):
            return float(s)
    out = ''.join(b[1] if isinstance(b, tuple) else b.upper() for b in buf)
    return Sym(out)

def read_all(text):
    toks = list(tokenize(text)); pos = [0]
    def rd():
        t = toks[pos[0]]; pos[0] += 1
        punct = type(t) is str
        if punct and t == '(':
            lst = []
            while not (type(toks[pos[0]]) is str and toks[pos[0]] == ')'):
                if toks[pos[0]] == '.' :
                    pass
                lst.append(rd())
            pos[0] += 1
            return lst
        if punct and t == "'":
            return [Sym('QUOTE'), rd()]
        if punct and t == ')':
            return rd()   # stray close paren: skip
        return t
    out = []
    while pos[0] < len(toks):
        out.append(rd())
    return out

def pr(x):
    if isinstance(x, list): return '(' + ' '.join(pr(y) for y in x) + ')'
    if isinstance(x, Str):
        return x if re.fullmatch(r'[A-Z0-9<>=#&!*+\-/:.?$%^_]+', x) and x else '|' + x + '|'
    return str(x)
