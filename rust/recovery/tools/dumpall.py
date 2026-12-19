import sys; sys.path.insert(0,'/home/claude/tools')
from emit import *
rows=sorted(Ps,key=lambda p: split_id(pid(p))[2])
serials=[split_id(pid(p))[2] for p in rows]
import collections
dup=[k for k,v in collections.Counter(serials).items() if v>1]
print('n',len(rows),'serial range',serials[0],serials[-1],'dups',dup[:10], 'missing', len(set(range(serials[0],serials[-1]+1))-set(serials)))
with open('/home/claude/work/haunt_ops4_raw.txt','w') as f:
    for p in rows: f.write(fmt(p)+'\n\n')
