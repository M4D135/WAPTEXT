# Vérifie les liens locaux et les ancres des guides Markdown (règle d'ancre de GitHub).
import re,sys,pathlib,unicodedata
root=pathlib.Path(sys.argv[1]).resolve()
def slug(t):
    t=re.sub(r'\[([^\]]*)\]\([^)]*\)',r'\1',t).strip().lower()
    t=re.sub(r'[`*]','',t)
    out=''.join(c for c in t if c in ' -_' or unicodedata.category(c)[0] in 'LN' or unicodedata.category(c)=='Mn')
    return out.replace(' ','-')
def ancres(p):
    s=set();n={};code=False
    for l in p.read_text(encoding='utf-8').splitlines():
        if re.match(r'^(```|~~~)',l): code=not code
        m=not code and re.match(r'^#{1,6}\s+(.*?)\s*#*$',l)
        if m:
            k=slug(m[1]);i=n.get(k,0);n[k]=i+1;s.add(k if not i else f'{k}-{i}')
    return s
bad=0
files=[*root.glob('*.md'),*root.glob('docs/*.md'),root/'Atelier/README.md']
for f in files:
    for i,l in enumerate(f.read_text(encoding='utf-8').splitlines(),1):
        for u in re.findall(r'\]\(([^)\s]+)\)',l):
            m=re.match(r'https://github.com/M4D135/WAPTEXT/blob/[^/]+/([^#]*)(#.*)?$',u)
            if m: p,a=root/m[1],(m[2] or '')[1:]
            elif re.match(r'[a-z]+:',u): continue
            else:
                p,_,a=u.partition('#');p=(f.parent/p).resolve() if p else f
            if not p.exists(): print(f'{f.relative_to(root)}:{i} absent {u}');bad+=1
            elif a and p.suffix=='.md' and a not in ancres(p): print(f'{f.relative_to(root)}:{i} ancre {u}');bad+=1
print('liens à corriger :',bad)
