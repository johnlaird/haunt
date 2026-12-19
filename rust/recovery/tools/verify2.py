import sys; sys.path.insert(0,'/home/claude/tools')
from emit import *
import mlread, pickle, collections
from mlread import Sym
src=pickle.load(open('/home/claude/work/src.pkl','rb'))
rows=sorted(Ps,key=lambda p: split_id(pid(p))[2])
def isvar(x): return isinstance(x,str) and len(x)>1 and x[0] in '=#<>' and not x.startswith('<') or (isinstance(x,str) and len(x)>1 and x[0]=='=')
def isvar(x):
    return isinstance(x,str) and not isinstance(x,mlread.Str) and len(x)>1 and x[0] in '=#' 
def split(p):
    i=[k for k,x in enumerate(p) if x=='-->'][0]; return p[:i],p[i+1:]
def negfix(seq):
    out=[];i=0
    while i<len(seq):
        x=seq[i]
        if x=='-' and not isinstance(x,mlread.Str): out.append([Sym('<NOT>'),negfix_one(seq[i+1])]); i+=2
        else: out.append(negfix_one(x)); i+=1
    return out
def negfix_one(x):
    if isinstance(x,list) and x and x[0]=='<NOT>': return [x[0]]+negfix(x[1:])
    return x
def count(x,c):
    if isinstance(x,list): [count(y,c) for y in x]
    elif isvar(x): c['='+x[1:]]+=1
def canon(lhs,rhs):
    lhs=negfix(lhs)
    c=collections.Counter(); count(lhs,c); count(rhs,c)
    ren={}
    def cv(x):
        if isinstance(x,list):
            if x and x[0] in ('<ANY>','<GT>','<LT>','<NOTANY>','<<','>>'): return tuple([str(x[0])]+[str(y) for y in x[1:]])
            return seq(x)
        if isvar(x):
            k='='+x[1:]
            if c[k]<=1 and x[0]=='=': return '='
            if k not in ren: ren[k]='v%d'%len(ren)
            return x[0]+ren[k]
        if isinstance(x,str): return str(x)
        return x
    def seq(l):
        out=[];i=0
        items=[cv(y) for y in l] if False else None
        res=[]; cur=None
        i=0
        while i<len(l):
            if l[i]=='&' and not isinstance(l[i],mlread.Str) and res:
                prev=res.pop(); nxt=cv(l[i+1])
                grp=list(prev[1]) if isinstance(prev,tuple) and prev and prev[0]=='&' else [prev]
                grp.append(nxt); res.append(('&',tuple(sorted(grp,key=repr)))); i+=2
            else:
                res.append(cv(l[i])); i+=1
        # drop redundant '=' members inside & groups
        out=[]
        for r in res:
            if isinstance(r,tuple) and r and r[0]=='&':
                g=[x for x in r[1] if x!='=']
                out.append(g[0] if len(g)==1 else ('&',tuple(g)))
            else: out.append(r)
        return tuple(out)
    return seq(lhs)
bad=0
for k,((f,sp),p) in enumerate(zip(src,rows),1):
    lhs,rhs=split(sp)
    ces,_=production(p)
    dl=mlread.read_all('('+' '.join(ces)+')')[0]
    a=canon(lhs,rhs); b=canon(dl,rhs)
    if a!=b:
        bad+=1
        if True: print('#%d %s\n  src %s\n  bin %s\n  ca %s\n  cb %s'%(k,f,mlread.pr(lhs),' '.join(ces),a,b))
print('LHS mismatches',bad)
