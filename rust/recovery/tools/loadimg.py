import re,sys,pickle
src=open(sys.argv[1]).read()
body=src[src.index('image_data[] = {')+16:]
body=body[:body.index('};')]
mem=[0]*(1<<18)
# runs: /*addr*/ start, count, words...
toks=re.findall(r'/\*\d+\*/|0[0-7]*|[1-9]\d*',body)
i=0
while i<len(toks) and toks[i].startswith("/*"):
    assert toks[i].startswith('/*'),toks[i:i+3]
    start=int(toks[i+1],8); n=int(toks[i+2],8); 
    for k in range(n): mem[start+k]=int(toks[i+3+k],8)
    i+=3+n
pickle.dump(mem,open(sys.argv[2],'wb'))
print('loaded',sum(1 for w in mem if w))
