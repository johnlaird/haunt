"""Emit decompiled OPS4 productions as source text."""
import sys
sys.path.insert(0, '/home/claude/tools')
from recon import *


class UF:
    def __init__(s): s.p = {}
    def f(s, x):
        s.p.setdefault(x, x)
        while s.p[x] != x:
            s.p[x] = s.p[s.p[x]]; x = s.p[x]
        return x
    def u(s, a, b): s.p[s.f(a)] = s.f(b)


def pid(p):
    return fixval(mem[tolist(p)[1]])

def split_id(i):
    a = i // 10**6; r = i % 10**6
    return a, (r // 5000) * 5, r % 5000


def lisp_text(a):
    """Print RHS list structure in source form."""
    return S(a)


def production(p, reverse=True):
    ces, eqs = build(p)
    binds, rhs = rhs_binds(p)
    n = len(ces)
    uf = UF(); names = {}; neg_ops = []
    for nm, i in binds:
        o, t, pa, s = locpath(i)
        k = (t, pa, s); uf.f(k); names.setdefault(uf.f(k), nm)
    for (x, y, op) in eqs:
        if op == '=':
            rx, ry = uf.f(x), uf.f(y)
            nx, ny = names.get(rx), names.get(ry)
            uf.u(x, y)
            r = uf.f(x)
            names[r] = nx or ny
        else:
            neg_ops.append((x, y, op))
    # assign generated names
    gen = [0]
    def name_of(k):
        r = uf.f(k)
        if not names.get(r):
            gen[0] += 1; names[r] = '=V%d' % gen[0]
        return names[r]
    for (x, y, op) in neg_ops:
        name_of(y)
    # collect occurrences per CE
    occ = collections.defaultdict(dict)   # tok -> {(path,single): text}
    for k in list(uf.p.keys()):
        t, pa, s = k
        occ[t][(pa, s)] = name_of(k)
    for (x, y, op) in neg_ops:
        t, pa, s = x
        occ[t][(pa, s)] = op + name_of(y)[1:]
    out_ces = []
    for ce in ces:
        o = occ.get(ce.tok, {})
        whole = o.pop(((1,), False), None)
        txt = ce_text(ce, o)
        if whole and txt == '=':
            txt = whole
        elif whole:
            txt += ' & ' + whole
        if ce.neg:
            txt = '(<NOT> %s)' % txt
        out_ces.append(txt)
    if reverse:
        out_ces = out_ces[::-1]
    rhs_txt = [lisp_text(x) for x in rhs]
    return out_ces, rhs_txt


def ce_text(ce, o):
    if ce.whole is not None:
        return ce.whole
    top = {}   # pos -> text or nested dict
    nested = collections.defaultdict(dict)
    seg = None
    for path, c in ce.const.items():
        if len(path) == 1: top[path[0]] = c
        else: nested[path[0]][path[1:]] = c
    for (pos, fn, args) in ce.user:
        prev = top.get(pos)
        t = '(%s %s)' % (fn, ' '.join(args))
        top[pos] = t if prev is None else prev + ' & ' + t
    for (path, single), v in o.items():
        if single:
            if len(path) == 1:
                top[path[0]] = v if path[0] not in top else v + ' & ' + top[path[0]]
            else:
                nested[path[0]][path[1:]] = v
        else:
            if len(path) == 1:
                seg = (path[0], v)
            else:
                nested[path[0]][('seg',) + path[1:]] = v
    length = ce.len
    if length is None and not top and seg is None and not nested:
        return '='
    known = max(list(top) + list(nested) + ([seg[0] - 1] if seg else []) or [0])
    if length is None or (ce.plus and known > length):
        length = max(length or 0, known)
    items = []
    for i in range(1, length + 1):
        if i in nested:
            items.append(nested_text(nested[i]))
        elif i in top:
            items.append(top[i])
        else:
            items.append('=')
    if seg:
        if seg[0] != length + 1:
            items.append(';;seg@%d' % seg[0])
        items += ['!', seg[1]]
    elif ce.plus:
        items += ['!', '=']
    return '(' + ' '.join(items) + ')'


def nested_text(d):
    mx = max(k[0] for k in d if k[0] != 'seg') if any(k[0] != 'seg' for k in d) else 0
    items = []
    for i in range(1, mx + 1):
        items.append(d.get((i,), '='))
    for k, v in d.items():
        if k[0] == 'seg': items += ['!', v]
    return '(' + ' '.join(items) + ')'


def fmt(p, reverse=True):
    ces, rhs = production(p, reverse)
    a, b, serial = split_id(pid(p))
    lines = ['(SYSTEM ;; #%d  [rank %d/%d]' % (serial, a, b)]
    lines.append(' (' + '\n  '.join(ces))
    lines.append('  -->')
    lines.append('  ' + '\n  '.join(rhs) + '))')
    return '\n'.join(lines)
