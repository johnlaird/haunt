import pickle,collections
mem=pickle.load(open('/home/claude/work/mem.pkl','rb'))
L=lambda w:w>>18; R=lambda w:w&0o777777
N=len(mem)
def unpack(w): return ''.join(chr((w>>(29-7*k))&0x7f) for k in range(5))
def pname_of(lst,limit=60):
    s='';p=lst;n=0
    while p and n<limit:
        if p>=N: return None
        c=mem[p]; f=L(c)
        if f==0 or f>=N: return None
        w=mem[f]
        if w&1: return None
        t=unpack(w)
        s+=t; p=R(c); n+=1
    if p: return None
    s=s.rstrip('\0')
    if '\0' in s or any(ord(ch)>126 for ch in s): return None
    return s
# find symbols
sym={}
ST=pickle.load(open('/home/claude/work/st.pkl','rb'))
for a in range(1,N):
    if ST[a>>9][1]!='SYMBOL': continue
    w=mem[a]; s2=L(w)
    if 0<s2<N-1:
        pl=R(mem[s2+1])
        if pl:
            nm=pname_of(pl)
            if nm is not None: sym[a]=nm
pages=collections.Counter(a>>9 for a in sym)
print('symbols',len(sym)); print(sorted((oct(p<<9),c) for p,c in pages.items() if c>20))
pickle.dump(sym,open('/home/claude/work/sym.pkl','wb'))
