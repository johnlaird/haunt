import sys; sys.path.insert(0,'/home/claude/tools')
from emit import *
import mlread
from mlread import Sym, Str
def topy(a):
    t=typ(a)
    if t=='nil': return []
    if t=='sym': return Sym(sym[a])
    if t=='fix': return fixval(mem[a])
    if t=='list': return [topy(x) for x in tolist(a)]
    return ('?',t)
src=[]
for f in ['hauntp','haunth','haunto','hauntb']:
    forms=mlread.read_all(open('/home/claude/work/its_haunt/%s.mps'%f,encoding='latin-1').read())
    for fm in forms:
        if isinstance(fm,list) and fm and isinstance(fm[0],str) and fm[0].upper()=='SYSTEM':
            for p in fm[1:]:
                if isinstance(p,list): src.append((f,p))
                else: print('NAME?',f,p)
print('source productions',len(src))
rows=sorted(Ps,key=lambda p: split_id(pid(p))[2])
def split(p):
    i=[k for k,x in enumerate(p) if x=='-->'][0]; return p[:i],p[i+1:]
def norm(x):
    if isinstance(x,list): return [norm(y) for y in x]
    if isinstance(x,str): return ''.join(c for c in str(x).replace('\r\n','\n') if c>=' ' or c=='\n')
    return x
bad=0
for k,((f,sp),p) in enumerate(zip(src,rows),1):
    lhs,rhs=split(sp)
    drhs=topy(tolist(tolist(p)[2])[1]) if False else [topy(x) for x in tolist(tolist(p)[2])[1:]]
    if norm(rhs)!=norm(drhs):
        bad+=1
        if bad<6: print('RHS MISMATCH #%d %s\n  src %s\n  bin %s'%(k,f,mlread.pr(rhs)[:300],mlread.pr(drhs)[:300]))
print('rhs mismatches',bad)
import pickle; pickle.dump(src,open('/home/claude/work/src.pkl','wb'))
