import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from org import *; from scipy.spatial import cKDTree
IN=field.load('/home/user/anat/male/IN.npz'); mx=A(-1,1,1)
MO=['Testis','Epididymis','Ductus deferens','Seminal gland','Prostate','Ejaculatory duct','Glans penis','Corpus cavernosum of penis','Corpus spongiosum of penis','Urethra','Urinary bladder']
def pts(p):
    q=IN(m.v(p)) if p['v'][1] else IN(m.l(p)[:,:3]); return np.concatenate([q,q*mx]) if p['x'] else q
B={n:np.concatenate([pts(p) for p in m.find(n)]) for n in MO}
U=organ('uterus'); BL=organ('urinary-bladder'); OV={**organ('ovary-l'),**organ('ovary-r')}; TU={**organ('fallopian-tube-l'),**organ('fallopian-tube-r')}
def solid(d): return np.concatenate([v for v,_ in d.values()])
tb=cKDTree(np.concatenate([B['Urinary bladder'],B['Prostate'],B['Seminal gland']])); te=cKDTree(np.concatenate([B[k] for k in ('Testis','Epididymis','Ductus deferens','Glans penis','Corpus cavernosum of penis','Corpus spongiosum of penis','Urethra')]))
tf=cKDTree(np.concatenate([solid(U),solid(BL),solid(OV),solid(TU)]))
from scipy.spatial import ConvexHull
class Hull:
    def __init__(s,v): s.e=ConvexHull(v).equations
    def contains(s,q): return (q@s.e[:,:3].T+s.e[:,3]<0).all(1)
hull={k:Hull(solid(d)) for k,d in (('uterus',U),('bladder',BL))}; ov=[Hull(v) for v,t in OV.values()]
print('--- near the bladder, prostate, seminal glands of the man'); 
for p in m.parts:
    if p['s'] in('patch','skin','bone') or p['n'] in MO: continue
    q=pts(p); d=tb.query(q)[0]; e=te.query(q)[0]; 
    if d.min()<.010 or e.min()<.004:
        ins=[k for k,h in hull.items() if h.contains(q).any()]+(['ovary'] if any(o.contains(q).any() for o in ov) else [])
        print(p['i'],p['s'],p['n'],p['d'],'| to bladder etc. mm',round(d.min()*1000,1),'share within 12 mm',round((d<.012).mean(),2),'| to genitals',round(e.min()*1000,1),'share',round((e<.006).mean(),2),'| inside',ins)
print('--- inside her uterus, bladder or ovaries, not listed above')
for p in m.parts:
    if p['s'] in('patch','skin','bone') or p['n'] in MO: continue
    q=pts(p); d=tb.query(q)[0]; e=te.query(q)[0]
    if d.min()<.010 or e.min()<.004: continue
    ins=[k for k,h in hull.items() if h.contains(q).any()]+(['ovary'] if any(o.contains(q).any() for o in ov) else [])
    if ins: print(p['i'],p['s'],p['n'],p['d'],ins)
print('organs',[(p['n'],p['d'],p['z']) for p in m.parts if p['s']=='organ' and pts(p)[:,1].min()<.95])
