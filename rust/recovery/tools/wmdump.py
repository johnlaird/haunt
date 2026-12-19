import sys; sys.path.insert(0,'/home/claude/tools')
from lisp import *
def getprop(a,key):
    p=plist(a)
    while p and typ(p)=='list':
        k=car(p); p2=cdr(p)
        if typ(k)=='sym' and sym[k]==key: return car(p2)
        p=cdr(p2) if p2 else 0
    return None
els=[]
for a,nm in sym.items():
    v=getprop(a,'WMPART*')
    if v:
        for e in tolist(v):
            els.append((fixval(mem[cdr(e)]), show(car(e))))
els.sort()
with open('/home/claude/work/haunt_ops4_initial_wm.txt','w') as f:
    f.write(';; Initial OPS4 working memory saved in HAUNT.EXE (time tag, element)\n')
    for t,e in els: f.write('%3d  %s\n'%(t,e))
print(len(els))
