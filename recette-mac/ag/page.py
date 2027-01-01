#!/usr/bin/env python3
# page.py <racine> : même assemblage que src/bin/assembler.rs, sans attendre cargo. L’essai Rust « identity » compare ensuite les deux.
import sys,os,re
r=os.path.abspath(sys.argv[1])
def lire(p): return open(p,encoding='utf-8',newline='').read().lstrip('\ufeff').replace('\r\n','\n')
src=lire(r+'/Rust/src/bin/assembler.rs'); noms=re.findall(r'"([a-z][a-z0-9-]*)"',src.split('const MODULES',1)[1].split('];',1)[0])
assert len(set(noms))==len(noms),'module chargé deux fois : '+str([n for n in noms if noms.count(n)>1])
i=r+'/Rust/interface/'; t=lire(i+'index.html'); assert t.count('</body>')==1
t=t.replace('/* NAVIGATION */',lire(i+'nav.css'))
codes=[lire(i+n+'.js') for n in noms]
for n,c in zip(noms,codes): assert c and '</script>' not in c.lower(),n
f=r+'/DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'; os.makedirs(os.path.dirname(f),exist_ok=True)
page=t.replace('</body>','<script>\n'+'\n'.join(codes)+'\n</script>\n</body>')
open(f,'w',encoding='utf-8',newline='').write(page); print('page assemblée,',len(page.encode()),'octets,',len(noms),'modules')
