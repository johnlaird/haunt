import re,sys
def tokenize(s):
    i=0;n=len(s);out=[]
    while i<n:
        c=s[i]
        if c==';':
            while i<n and s[i]!='\n': i+=1
        elif c in '()': out.append(c); i+=1
        elif c.isspace(): i+=1
        elif c=='|':
            j=i+1; buf=''
            while j<n and s[j]!='|':
                if s[j]=='/' : buf+=s[j+1]; j+=2
                else: buf+=s[j]; j+=1
            out.append(('STR',buf)); i=j+1
        else:
            j=i
            while j<n and not s[j].isspace() and s[j] not in '()|;':
                if s[j]=='/': j+=2
                else: j+=1
            out.append(s[i:j].upper()); i=j
    return out
def parse(toks):
    stack=[[]]
    for t in toks:
        if t=='(': stack.append([])
        elif t==')':
            x=stack.pop(); stack[-1].append(x)
        else: stack[-1].append(t)
    return stack[0]
def prods(files):
    res=[]
    for f in files:
        for form in parse(tokenize(open(f,encoding='latin-1').read())):
            if isinstance(form,list) and form and form[0]=='SYSTEM':
                items=form[1:]; i=0
                while i<len(items):
                    if not isinstance(items[i],list): i+=1; continue
                    m=items[i]; i+=1
                    if '-->' in m:
                        k=m.index('-->'); res.append((f.split('/')[-1],m[:k],m[k+1:]))
    return res
