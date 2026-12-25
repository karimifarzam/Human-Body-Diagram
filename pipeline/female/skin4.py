# The skin gives way where something inside would come through that does not in the man
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from outside import *; import field
def run(verbose=True):
    m=sk.m; g=field.load('/home/user/anat/male/OUT0.npz'); PT=np.load('/home/user/anat/male/patch.npz'); v,t=closed(V); Wm=Within(v,t); cand=[]
    for p in m.parts:
        if p['s'] in('skin','patch','brain','organ') or 'penis' in p['n'] or 'testi' in p['n']: continue
        q=m.v(p) if len(m.v(p)) else m.l(p)[:,:3]; cand.append(q)
    q=np.concatenate(cand); f=IN(q); X=g(V); tr=cKDTree(X); d,_=tr.query(np.c_[abs(f[:,0]),f[:,1:]]); near=d<.012; q,f=q[near],f[near]; ok=Wm(q)&(f[:,1]>.09)&(f[:,1]<.70)&(abs(f[:,0])<.17); q,f=q[ok],f[ok]; f=np.c_[abs(f[:,0]),f[:,1:]]; # the legs; elsewhere it is as good as in the man
    X=X; print('places near the skin',len(f))
    for it in range(4):
        X=g(V); n=vnormals(X,T); W=Within(*closed(X,PT)); tr=cKDTree(X); d,i=tr.query(f); s=((f-X[i])*n[i]).sum(1); o=~W(f); need=np.where(o,d,-np.abs(s))+.0016; bad=need>0; print(it,'outside',o.sum(),'deepest mm',round(d[o].max()*1000,2) if o.any() else 0,'too close',bad.sum(),flush=True)
        if o.sum()<40 and it>1: break
        push=np.zeros(len(X)); tb=cKDTree(X[i[bad]]); dd,ii=tb.query(X,k=12,distance_upper_bound=.03); val=np.where(np.isfinite(dd),need[bad][np.minimum(ii,bad.sum()-1)]*np.exp(-(np.minimum(dd,1)/.012)**2),0).max(1); push=val*1.05
        idx=np.unique(np.r_[np.random.default_rng(it).permutation(len(V))[:60000],np.where(push>2e-4)[0]]); idx=idx[~GEN[idx]]; g=field.solve(V[idx],X[idx]+n[idx]*push[idx,None],lam=.015,steps=(.008,),start=g,verbose=False,its=140,tol=5e-4)
    field.save(g,'/home/user/anat/male/OUT.npz'); X=g(V); np.save('/home/user/anat/male/skin_f.npy',X); return g
if __name__=='__main__': run()
