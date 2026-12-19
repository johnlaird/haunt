"""Reader for the MacLisp heap inside the HAUNT.EXE core image."""
import pickle, collections
mem = pickle.load(open('/home/claude/work/mem.pkl', 'rb'))
sym = pickle.load(open('/home/claude/work/sym.pkl', 'rb'))
ST = pickle.load(open('/home/claude/work/st.pkl', 'rb'))
L = lambda w: w >> 18
R = lambda w: w & 0o777777

TYPES = {'LIST': 'list', 'FIXNUM': 'fix', 'HUNK4': 'h4', 'HUNK8': 'h8', 'FLONUM': 'flo',
         'BIGNUM': 'big', 'ARRAY': 'arr', 'SYMBOL': 'sym'}

def typ(a):
    if a == 0:
        return 'nil'
    t = TYPES.get(ST[a >> 9][1], '?')
    if t == 'sym' and a not in sym:
        return 'sym?'
    return t

def fixval(w):
    return w - (1 << 36) if w >> 35 else w

def car(a): return L(mem[a])
def cdr(a): return R(mem[a])

def tolist(a, lim=100000):
    out = []
    while a and typ(a) == 'list' and len(out) < lim:
        out.append(car(a)); a = cdr(a)
    return out

def hunk(a):
    n = 2 if typ(a) == 'h4' else 4
    slots = []
    for i in range(n):
        w = mem[a + i]; slots += [R(w), L(w)]
    return slots  # slots[i] == (CXR i h)

def symname(a):
    n = sym[a]
    if n == '': return '||'
    plain = n and all((c.isupper() or not c.isalpha()) for c in n) and not any(c in n for c in ' ()|;"\'')
    if plain: return n
    esc = ''.join(c if (32 <= ord(c) < 127 or c in '\r\n\t') else '^%c' % (ord(c) + 64) for c in n)
    return '|' + esc.replace('|', '\\|') + '|'

def show(a, depth=0, maxdepth=60, budget=None):
    if budget is None:
        budget = [200000]
    budget[0] -= 1
    if budget[0] < 0:
        return '…'
    t = typ(a)
    if t == 'nil': return 'NIL'
    if t == 'sym': return symname(a)
    if t == 'fix': return str(fixval(mem[a]))
    if t == 'flo': return 'F%o' % mem[a]
    if depth > maxdepth: return '#<%s %o>' % (t, a)
    if t == 'list':
        out = []; p = a; n = 0
        while p and typ(p) == 'list' and n < 2000:
            out.append(show(car(p), depth + 1, maxdepth, budget)); p = cdr(p); n += 1
        s = '(' + ' '.join(out)
        if p: s += ' . ' + show(p, depth + 1, maxdepth, budget)
        return s + ')'
    if t in ('h4', 'h8'):
        sl = hunk(a)
        return '{' + ' '.join(show(x, depth + 1, maxdepth, budget) for x in sl) + '}'
    return '#<%s %o>' % (t, a)

def plist(a): return R(mem[a])
def value(a): return R(mem[R(mem[L(mem[a])])])

byname = collections.defaultdict(list)
for _a, _n in sym.items():
    byname[_n].append(_a)
