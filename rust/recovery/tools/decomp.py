"""Decompile the OPS4 Rete network in HAUNT.EXE back into productions."""
import sys, pickle, collections
sys.path.insert(0, '/home/claude/tools')
from lisp import *

ROOT = value(byname['FIRST-NODE#'][0])
LOCBASE = 0o51430

def loc(i):
    w = mem[LOCBASE + i // 2]
    return L(w) if i % 2 == 0 else R(w)

def head(a):
    if typ(a) == 'list' and typ(car(a)) == 'sym':
        return sym[car(a)]
    if typ(a) in ('h4', 'h8'):
        return sym.get(hunk(a)[1])
    return None

def S(a): return show(a, maxdepth=50)

# ---- walk the network, record producer of each node ----
producer = {}       # node -> (kind, parentnode)
alpha_tests = {}    # test node -> (desc, parent)
seen = set()
Ps = []
twos = []

def succs(n):
    h = head(n)
    if h == '&BUS': return tolist(tolist(n)[1])
    if h in ('&ATOM', '&LEN', '&LEN+'): return tolist(hunk(n)[2])
    if h == '&USER': return tolist(tolist(n)[1])
    if h in ('&VNO', '&VEX', '&NOT'): return tolist(hunk(n)[2])
    if h == '&MEM': return []        # memories feed joins via f1/f2 lists
    if h == '&TWO': return []
    return []

stack = [ROOT]
while stack:
    n = stack.pop()
    if n in seen: continue
    seen.add(n)
    h = head(n)
    if h == '&P': Ps.append(n); continue
    if h == '&TWO': twos.append(n)
    if h == '&MEM':
        f = tolist(n)
        for j in tolist(f[1]) + tolist(f[2]):
            stack.append(j)
        continue
    for s in succs(n):
        producer.setdefault(s, []).append(n)
        stack.append(s)
    if h == '&TWO':
        for j in tolist(tolist(n)[2]):
            producer.setdefault(('two', j), []).append(n)
            stack.append(j)

def alpha_pattern(n):
    """List of tests from root down to node n (exclusive of n if n is mem/&P)."""
    tests = []
    while True:
        h = head(n)
        if h == '&BUS': break
        if h in ('&ATOM', '&LEN', '&LEN+'):
            sl = hunk(n)
            tests.append((h, sl[0], fixval(mem[sl[3]]) if typ(sl[3]) == 'fix' else S(sl[3])))
        elif h == '&USER':
            f = tolist(n)
            tests.append(('&USER', fixval(mem[f[2]]) if typ(f[2]) == 'fix' else S(f[2]), f[3], f[4]))
        ps = producer.get(n)
        if not ps:
            return None
        n = ps[0]
    return list(reversed(tests))

def pattern_text(tests):
    length = None; plus = False; items = {}; whole = None; extra = []
    for t in tests:
        if t[0] == '&LEN': length = fixval(mem[t[1]]); plus = False
        elif t[0] == '&LEN+': length = fixval(mem[t[1]]); plus = True
        elif t[0] == '&ATOM':
            pos = t[2]
            if pos == 0: whole = S(t[1])
            else: items.setdefault(pos, []).append(S(t[1]))
        elif t[0] == '&USER':
            items.setdefault(t[1], []).append('(%s %s)' % (S(t[2]), ' '.join(S(x) for x in tolist(t[3]))))
    if whole is not None and not items:
        return whole
    return {'len': length, 'plus': plus, 'items': items}

def mem_source(m):
    ps = producer.get(m, [])
    return ps

def token_of(node):
    """Return list of CE descriptors for the token arriving at node (mem or alpha)."""
    h = head(node)
    if h == '&MEM':
        ps = producer.get(node, [])
        if not ps: return [('?mem', node)]
        return token_of_out(ps[0], node)
    return [('ce', alpha_pattern(node), node)]

def token_of_out(src, target):
    h = head(src)
    if h in ('&ATOM', '&LEN', '&LEN+', '&USER', '&BUS'):
        pat = alpha_pattern(src)
        return [('ce', pat, src)]
    if h in ('&VNO', '&VEX', '&NOT'):
        return join_token(src)
    return [('?', src)]

def join_sides(j):
    sl = hunk(j); h = head(j)
    if h == '&VNO': return sl[3], sl[0], None, None
    if h == '&VEX': return sl[3], sl[4], sl[0], sl[5]
    if h == '&NOT':
        two = producer.get(('two', j))
        return sl[3], ('two', two[0] if two else None), sl[0], sl[5]
    raise ValueError(h)

ORDER = 'AB'

def join_token(j):
    h = head(j)
    a, b, la, lb = join_sides(j)
    ta = token_of(a)
    if h == '&NOT':
        two = b[1]
        tb = [('notce', alpha_pattern(producer[two][0]) if two and producer.get(two) else None, two)]
        return ta + [('not', tb, j)]
    tb = token_of(b)
    return ta + tb if ORDER == 'AB' else tb + ta
