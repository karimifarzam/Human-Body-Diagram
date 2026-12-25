# The area around the man's genitals, relaxed to a plain surface: where its skin lies in a woman
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skin2 import *; from scipy.spatial import cKDTree; from patch2 import cot
def relaxed(own,F=None,reach=.034):
    b=border_ids(); d,_=cKDTree(V[b]).query(V); free=(d<reach)|GEN; P=np.concatenate([own,own*mx])[FIRST]; f=np.concatenate([free,free])[FIRST]
    # only the triangles around the free part
    keep=f.copy(); 
    for _ in range(3): keep[np.unique(TW[keep[TW].any(1)])]=True
    t=TW[keep[TW].all(1)]; ids=np.unique(t); rm=np.full(len(P),-1); rm[ids]=np.arange(len(ids)); t=rm[t]; Q=P[ids].copy(); fr=f[ids]
    L,ar=cot(np.concatenate([V,V*mx])[FIRST][ids],t,False)
    K=(L@sp.diags(1/np.maximum(ar,np.median(ar)*.2))@L).tocsc(); a=K[fr][:,fr].tocsc(); r=-K[fr][:,~fr]@Q[~fr]; s=sla.splu(a); Q[fr]=np.stack([s.solve(r[:,k]) for k in range(3)],1)
    R=P.copy(); R[ids]=Q; return R[INV],free,d
def border_ids():
    t=T[GEN[T].any(1)&~GEN[T].all(1)]; t2=T[GEN[T].all(1)]; e=np.concatenate([t2[:,[0,1]],t2[:,[1,2]],t2[:,[2,0]]]); s=np.sort(e,1); u,c=np.unique(s,axis=0,return_counts=True); q=np.unique(u[c==1]); return q[V[q,0]>1e-4]
if __name__=='__main__':
    F=pickle.load(open('/home/user/anat/male/fstar.pkl','rb')); own=S0+vnormals(S0,T)*.0035; R_,free,d=relaxed(own,F); b=border_ids(); print('border now',R_[b].min(0).round(4),R_[b].max(0).round(4),'free',free.sum())
    from draw import raster; from PIL import Image; c=(224,190,165); g=(200,170,215); k=T[(R_[T][:,:,1].min(1)>.60)&(R_[T][:,:,1].max(1)<.90)&~armN[T].any(1)]; kk=[k[~GEN[k].all(1)],k[GEN[k].all(1)]]
    ims=[raster([(R_,kk[0],c),(R_*mx,kk[0][:,::-1],c),(R_,kk[1],g),(R_*mx,kk[1][:,::-1],g)],w,560,box=bx) for w,bx in (('front',((-.13,.62),(.13,.88))),('left',((-.16,.62),(.10,.88))),('below',((-.13,-.15),(.13,.11))))]
    W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); xx=0
    for i in ims: im.paste(i,(xx,0)); xx+=i.width
    im.save('../q/relax.png'); print(im.size)
