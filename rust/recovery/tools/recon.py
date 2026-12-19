import sys; sys.path.insert(0,'/home/claude/tools')
from decomp import *

def locpath(i):
    l=[x for x in tolist(loc(i))]
    op=S(l[0]); nums=[fixval(mem[x]) for x in l[1:]]
    tok=nums[0]; rest=nums[1:]
    single = len(rest)>=2 and rest[-1]==1
    path = tuple(rest[:-1]) if single else tuple(rest)
    return op,tok,path,single

class CE:
    def __init__(s,tests,neg=False):
        s.neg=neg; s.len=None; s.plus=False; s.const={}; s.user=[]; s.whole=None; s.vars={}
        for t in tests or []:
            if t[0]=='&LEN': s.len=fixval(mem[t[1]]); s.plus=False
            elif t[0]=='&LEN+': s.len=fixval(mem[t[1]]); s.plus=True
            elif t[0]=='&ATOM':
                p=t[2]
                if p==0: s.whole=S(t[1])
                elif p<0: s.const[(-p,)]=S(t[1])
                else:
                    op,tok,path,single=locpath(p); s.const[path]=S(t[1])
            elif t[0]=='&USER':
                s.user.append((-t[1],S(t[2]),[S(x) for x in tolist(t[3])]))

def build(p, ORDER='AB', LBREL='B'):
    """returns list of CE objects (token order) and list of (absloc, absloc, op) equalities"""
    eqs=[]
    def tok(node,base):
        h=head(node)
        if h=='&MEM':
            ps=producer.get(node,[]); return out(ps[0],base)
        return [CE(alpha_pattern(node))]
    def size(node):
        h=head(node)
        if h=='&MEM': return size(producer[node][0])
        if h in('&VNO','&VEX'):
            a,b,la,lb=join_sides(node); return size(a)+size(b)
        if h=='&NOT':
            a,b,la,lb=join_sides(node); return size(producer[b[1]][0])
        return 1
    def out(src,base=0):
        h=head(src)
        if h in('&VNO','&VEX'):
            a,b,la,lb=join_sides(src)
            sa=size(a); sb=size(b)
            offA = base+(0 if ORDER=='AB' else sb)
            offB = base+(sa if ORDER=='AB' else 0)
            ta=tok(a,offA); tb=tok(b,offB)
            res = ta+tb if ORDER=='AB' else tb+ta
            if h=='&VEX':
                for x,y in zip(tolist(la),tolist(lb)):
                    ox,tx,px,sx=locpath(fixval(mem[x])); oy,ty,py,sy=locpath(fixval(mem[y]))
                    bx = offA+tx
                    by = (offB+ty) if LBREL=='B' else base+ty
                    eqs.append(((bx,px,sx),(by,py,sy),ox))
            return res
        if h=='&NOT':
            a,b,la,lb=join_sides(src)
            two=b[1]
            pos_src=producer[two][0]
            ta=out(pos_src,base)
            negpat=tok(a,0)
            assert len(negpat)==1
            neg=negpat[0]; neg.neg=True
            negid=('neg',src)
            neg.negid=negid
            for x,y in zip(tolist(la),tolist(lb)):
                ox,tx,px,sx=locpath(fixval(mem[x])); oy,ty,py,sy=locpath(fixval(mem[y]))
                eqs.append(((negid,px,sx),(base+ty,py,sy),ox))
            return [neg]+ta
        return [CE(alpha_pattern(src))]
    ces=out(producer[p][0])
    k=0
    for c in ces:
        if not c.neg: k+=1; c.tok=k
        else: c.tok=c.negid
    return ces,eqs

def rhs_binds(p):
    body=tolist(tolist(p)[2])
    binds=[(S(car(x)),fixval(mem[cdr(x)])) for x in tolist(body[0])]
    return binds, body[1:]

def score(ORDER,LBREL):
    bad=0;tot=0
    for p in Ps:
        ces,eqs=build(p,ORDER,LBREL)
        binds,_=rhs_binds(p)
        locs=[(locpath(i)) for _,i in binds]
        allp=[(t,pa,s) for (o,t,pa,s) in locs]+[e[0] for e in eqs]+[e[1] for e in eqs]
        bytok={c.tok:c for c in ces}
        for (t,pa,s) in allp:
            tot+=1
            if t not in bytok: bad+=1; continue
            ce=bytok[t]
            if s and pa in ce.const: bad+=1
            elif s and ce.len is not None and not ce.plus and pa and pa[0]>ce.len: bad+=1
    return bad,tot
if __name__=='__main__':
    for o in ('AB','BA'):
        for r in ('B','C'):
            print(o,r,score(o,r))
