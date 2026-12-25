# What of the inside comes through the skin?
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skin2 import *; from scipy.spatial import cKDTree
def through(X,g,parts,far=.03):
    n=vnormals(X,T); ok=~GEN; t=cKDTree(np.concatenate([X[ok],X[ok]*mx])); nn=np.concatenate([n[ok],n[ok]*mx]); xx=np.concatenate([X[ok],X[ok]*mx]); r=[]
    for p,v in parts:
        q=g(v); d,i=t.query(q,k=4); s=np.einsum('nkj,nkj->nk',q[:,None]-xx[i],nn[i]); out=np.median(s,1); out=np.where(d[:,0]<far,out,-9); r.append((out,p,q))
    return r
if __name__=='__main__':
    m=sk.m; X=np.load('/home/user/anat/male/skin_f.npy'); P=[]
    for p in m.parts:
        if p['s'] in('skin','patch'): continue
        v=m.v(p) if len(m.v(p)) else m.l(p)[:,:3]; v=v[::max(1,len(v)//1500)]; P.append((p,v))
    for name,skin,g in (('man',V,lambda v:v),('woman',X,IN)):
        r=through(skin,g,P); bad=sorted([(float((o>0).mean()),float(o.max()*1000),p['s'],p['n'],q[o.argmax()].round(3).tolist()) for o,p,q in r if (o>.0003).any()],key=lambda x:-x[0]*x[1])
        print(name,'parts with places outside:',len(bad)); [print('  ',round(100*b[0],1),'%',round(b[1],1),'mm',*b[2:]) for b in bad[:26]]
