#!/usr/bin/env python3
"""Build maps/automap.tsv, the layout behind HAUNT 4.6.1's automatic map.

Every place the player can stand in is given an area (a submap: the
grounds, one floor of the house, one level of the ducts, one depth of the
ocean...) and a cell (x east, y north) in it.  Named rooms are placed by
hand below; the grid regions (lawn, wine racks, ocean, beach, ducts) are
generated.  The script then checks every n/s/e/w move it can find in the
1982 rules against the layout: a move between two places of one area must
go to the neighbouring cell in that direction.

    python3 tools/automap.py          # writes maps/automap.tsv, reports problems
"""
import collections, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sx import prods

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LISP = os.path.join(ROOT, 'lisp')
FILES = ['hauntp.mps', 'haunth.mps', 'haunto.mps', 'hauntb.mps']

# area id: (title, cell width, legend)
AREAS = {
    'outside':  ('Outside the wall', 1, 'B bus stop'),
    'grounds':  ('The grounds, inside the wall', 1, '# the house, G garage'),
    'ground':   ('The house, ground floor', 13, ''),
    'upper':    ('The house, second floor', 13, ''),
    'top':      ('The house, third floor', 13, ''),
    'cellar':   ('The cellar', 13, ''),
    'racks':    ('Among the wine racks', 1, ''),
    'duct0':    ('The air ducts, level 1', 1, 'D the large duct'),
    'duct1':    ('The air ducts, level 2', 1, ''),
    'duct2':    ('The air ducts, level 3', 1, ''),
    'springs':  ('The hot springs', 13, ''),
    'sphere':   ('The bathysphere', 13, ''),
}
for u in range(1, 7):
    AREAS['ocean%d' % u] = ('The ocean, ' + ('at the surface' if u == 6 else 'depth %d of 5' % (6 - u)), 1,
                            ': beach' if u == 6 else '')

# Named rooms: place -> (area, x, y, label).  Two places may share a cell
# when they are one room in two states (the stairs before and after they fall).
ROOMS = {
    'BUS STOP':        ('outside', 0, 1, 'B'),
    'FOYER':           ('ground', 0, 0, 'Foyer'),
    'CLOSET':          ('ground', -1, 0, 'Closet'),
    'MAIN HALL':       ('ground', 0, 1, 'Main hall'),
    'DARK HALL':       ('ground', -1, 1, 'Dark hall'),
    'SMELLY ROOM':     ('ground', -2, 1, 'Smelly room'),
    'LIBRARY':         ('ground', 1, 1, 'Library'),
    'SECRET STAIRS':   ('ground', 2, 1, 'Secret stair'),
    'STAIRS':          ('ground', 0, 2, 'Stairs'),
    'STAIRS DEBRIS':   ('ground', 0, 2, 'Rubble'),
    'BACK HALL':       ('ground', 0, 3, 'Back hall'),
    'DINING ROOM':     ('ground', -1, 3, 'Dining room'),
    'KITCHEN':         ('ground', 1, 3, 'Kitchen'),
    'ELEVATOR':        ('ground', 0, 4, 'Elevator'),
    'TOP OF ELEVATOR': ('ground', 0, 4, 'Elevator top'),
    'UPPER HALL':      ('upper', 0, 0, 'Upper hall'),
    'DARK ROOM':       ('upper', 0, -1, 'Dark room'),
    'DULL ROOM':       ('upper', 0, 1, 'Dull room'),
    'SMALL CLOSET':    ('upper', -1, 1, 'Small closet'),
    'LONG HALL':       ('upper', -1, 0, 'Long hall'),
    'DEAD END':        ('upper', -2, 0, 'Dead end'),
    'SECRET ROOM':     ('upper', 1, 0, 'Secret room'),
    'BEDROOM':         ('upper', 1, 2, 'Bedroom'),
    'BALCONY':         ('upper', 1, 3, 'Balcony'),
    'BATHROOM':        ('upper', 2, 2, 'Bathroom'),
    'BACKROOM':        ('upper', 3, 2, 'Backroom'),
    'LABORATORY':      ('top', 0, 0, 'Laboratory'),
    'BAR':             ('top', -1, 0, 'Bar'),
    'WINE CELLAR':     ('cellar', 0, 1, 'Wine cellar'),
    'CHEESE ROOM':     ('cellar', 1, 0, 'Cheese room'),
    'TORTURE CHAMBER': ('cellar', 0, 0, 'Torture room'),
    'DUCT':            ('duct0', 0, 0, 'D'),
    'HOT WATER':       ('springs', 0, 1, 'Hot water'),
    'BLACK WATER':     ('springs', 0, 0, 'Black water'),
    'HOTTER WATER':    ('springs', -1, 0, 'Hotter water'),
    'END DEAD':        ('springs', 1, 0, 'Dead end'),
    'HOT SPRING':      ('springs', -1, 1, 'Hot spring'),
    'CAVE':            ('springs', -1, 2, 'Cave'),
    'BATHYSPHERE':     ('sphere', 0, 0, 'Bathysphere'),
}
# Drawn whenever the area is on screen: the house, which no one can stand
# in, and the garage, which can be seen from the drive before you go in.
LANDMARKS = [('grounds', 5, 5, '#'), ('grounds', 7, 6, 'G')]

# Moves within one area that do not go to the next cell: the street
# outside the wall runs round the block back to the bus stop.
WRAPS = {('LAWN OSIDE 8 1', 'E', 'BUS STOP')}

def grid_places():
    out = {}
    for side, area in (('OSIDE', 'outside'), ('ISIDE', 'grounds')):
        for x in range(1, 9):
            for y in range(1, 9):
                out['LAWN %s %d %d' % (side, x, y)] = (area, x, y, '')
    out['LAWN ISIDE 7 6'] = ('grounds', 7, 6, 'G')
    for e in range(1, 13):
        for n in range(1, 13):
            out['WINE RACKS (%s) (%s)' % (' '.join('E' * e), ' '.join('N' * n))] = ('racks', e, n, '')
    for s in range(1, 7):
        for e in range(1, 7):
            for u in range(1, 7):
                out['OCEAN %d %d %d' % (s, e, u)] = ('ocean%d' % u, e, -s, '')
    for e in range(1, 7):
        out['BEACH %d' % e] = ('ocean6', e, 0, ':')
    return out

def const(e):
    return all(isinstance(x, str) and x[0] not in '=<!&' for x in e)

def flat(e):
    return ' '.join('(' + flat(x) + ')' if isinstance(x, list) else x for x in e)

def static_edges(P):
    """Moves (from, direction, to) between places named by constants."""
    edges = set()
    for f, lhs, rhs in P:
        lp = [e for e in lhs if isinstance(e, list) and e and e[0] == 'PLACE']
        rp = [e for e in rhs if isinstance(e, list) and e and e[0] == 'PLACE']
        go = [e[1] for e in lhs if isinstance(e, list) and len(e) == 2 and e[0] == 'GOING' and isinstance(e[1], str)]
        if lp and rp and go and const(lp[0]) and const(rp[0]):
            edges.add((flat(lp[0][1:]), go[0], flat(rp[0][1:])))
    return edges

def duct_places(edges):
    """Lay out each level of the ducts from the moves in the rules."""
    step = {'N': (0, 1), 'S': (0, -1), 'E': (1, 0), 'W': (-1, 0)}
    adj = collections.defaultdict(list)
    for a, d, b in edges:
        if a.startswith('DUCT') and b.startswith('DUCT') and d in step:
            adj[a].append((d, b))
    out = {}
    for lev in '012':
        start = 'DUCTZ' + lev
        pos = {start: (0, 0)}
        q = [start]
        while q:
            a = q.pop(0)
            for d, b in adj[a]:
                if b == 'DUCT' or b[-1] != lev:
                    continue
                p = (pos[a][0] + step[d][0], pos[a][1] + step[d][1])
                if b not in pos:
                    pos[b] = p
                    q.append(b)
        for p, (x, y) in pos.items():
            out[p] = ('duct' + lev, x, y, '')
    out['DUCT'] = ('duct0', pos_of(out, 'DUCTZ0')[0] + 1, pos_of(out, 'DUCTZ0')[1], 'D')
    return out

def pos_of(t, p):
    return t[p][1], t[p][2]

def sightings(P):
    """For each object, the lines the rules print when it is lying in the
    player's place.  The map shows an object once the game has printed one
    of these lines, or its name, in that place."""
    out = collections.defaultdict(list)
    for f, lhs, rhs in P:
        ins = [e for e in lhs if isinstance(e, list) and len(e) >= 3 and e[0] == 'IN'
               and isinstance(e[1], str) and e[1][0] not in '=<']
        if len(ins) != 1 or not any(isinstance(e, list) and e and e[0] == 'PLACE' for e in lhs):
            continue
        if any(isinstance(e, list) and e and e[0] == 'INPUT' for e in lhs):
            continue
        for w in rhs:
            if isinstance(w, list) and w and w[0] == '<WRITE>':
                text = [t[1] for t in w[1:] if isinstance(t, tuple)]
                if text and len(text[0].strip()) >= 15 and text[0].strip() not in out[ins[0][1]]:
                    out[ins[0][1]].append(text[0].strip())
                break
    return out

def main():
    P = prods([os.path.join(LISP, f) for f in FILES])
    edges = static_edges(P)
    table = dict(grid_places())
    table.update(duct_places(edges))
    table.update({k: v for k, v in ROOMS.items() if k != 'DUCT'})
    step = {'N': (0, 1), 'S': (0, -1), 'E': (1, 0), 'W': (-1, 0)}
    problems = 0
    names = set()
    for a, d, b in sorted(edges):
        names.update([a, b])
        if a not in table or b not in table:
            print('not on any map:', a if a not in table else b)
            problems += 1
            continue
        (aa, ax, ay, _), (ba, bx, by, _) = table[a], table[b]
        if aa == ba and d in step and (bx - ax, by - ay) != step[d] and (a, d, b) not in WRAPS:
            print('layout disagrees with the rules: %s -%s-> %s' % (a, d, b))
            problems += 1
    cells = collections.defaultdict(list)
    for p, (a, x, y, _) in table.items():
        cells[(a, x, y)].append(p)
    for k, ps in cells.items():
        if len(ps) > 1 and set(ps) not in ({'STAIRS', 'STAIRS DEBRIS'}, {'ELEVATOR', 'TOP OF ELEVATOR'}):
            print('cell shared by', ps)
            problems += 1
    os.makedirs(os.path.join(ROOT, 'maps'), exist_ok=True)
    with open(os.path.join(ROOT, 'maps', 'automap.tsv'), 'w') as f:
        f.write('# Generated by tools/automap.py from the 1982 rules; edit the script, not this file.\n')
        f.write('# AREA id width title | legend\n# MARK area x y char\n# SEES object line-that-shows-it\n# area x y label place\n')
        for k, (t, w, leg) in AREAS.items():
            f.write('AREA\t%s\t%d\t%s\t%s\n' % (k, w, t, leg))
        for obj, lines in sorted(sightings(P).items()):
            for line in lines:
                f.write('SEES\t%s\t%s\n' % (obj, line))
        for a, x, y, c in LANDMARKS:
            f.write('MARK\t%s\t%d\t%d\t%s\n' % (a, x, y, c))
        for p, (a, x, y, lab) in sorted(table.items(), key=lambda kv: (kv[1][0], -kv[1][2], kv[1][1], kv[0])):
            f.write('%s\t%d\t%d\t%s\t%s\n' % (a, x, y, lab, p))
    print('%d places in %d areas, %d moves checked, %d problems' % (len(table), len(AREAS), len(edges), problems))
    return 1 if problems else 0

if __name__ == '__main__':
    sys.exit(main())
