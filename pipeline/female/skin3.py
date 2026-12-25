import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skin2 import *; R=pickle.load(open('/home/user/anat/male/mhm.pkl','rb')); from scipy.spatial import cKDTree; import time
def subdivide(v,t,n=2): # finer and rounder copy of the form (Loop)
    u,i=np.unique(t,return_inverse=True); m=trimesh.Trimesh(v[u],i.reshape(-1,3),process=False); m=m.subdivide_loop(iterations=n); return np.asarray(m.vertices),np.asarray(m.faces)
def closest_on(P,v,t,k=12):
    "nearest place on a mesh: triangle and weights"
    c=v[t].mean(1); tr=cKDTree(c); _,i=tr.query(P,k=k); best=np.full(len(P),9.); bi=np.zeros(len(P),int); bw=np.zeros((len(P),3))
    for j in range(k):
        q=trimesh.triangles.closest_point(v[t[i[:,j]]],P); d=np.linalg.norm(q-P,axis=1); b=trimesh.triangles.points_to_barycentric(v[t[i[:,j]]],q); u=d<best; best[u]=d[u]; bi[u]=i[u,j]; bw[u]=b[u]
    return bi,bw,best
def spread_add(q): # averaged over neighbours, so that no step shows
    e=np.concatenate([T[:,[0,1]],T[:,[1,2]],T[:,[2,0]]]); w=FIRST; n=len(FIRST); f=np.zeros(n); f=np.r_[q,q][FIRST]; i=np.concatenate([TW[:,[0,1]],TW[:,[1,2]],TW[:,[2,0]]]); G=sp.coo_matrix((np.ones(2*len(i)),(np.r_[i[:,0],i[:,1]],np.r_[i[:,1],i[:,0]])),(n,n)).tocsr(); G=sp.diags(1/np.maximum(np.asarray(G.sum(1)).ravel(),1))@G
    for _ in range(60): f=.5*f+.5*(G@f)
    return f[INV]
def aim(q,n,tree,FV,FN,k=16,far=.045):
    "where the target form lies along the normal of each point"
    d,i=tree.query(q,k=k); c=np.einsum('nkj,nj->nk',FN[i],n); s=np.where(c>.35,d,9); b=s.argmin(1); r=np.arange(len(q)); ok=(s[r,b]<far); w=FV[i[r,b]]; m=FN[i[r,b]]
    # plane of the nearest place, met along the point's own normal
    den=np.einsum('ij,ij->i',n,m); h=np.einsum('ij,ij->i',w-q,m)/np.maximum(den,.35); near=q+n*h[:,None]; return near,ok
if __name__=='__main__':
    t0=time.time(); Y,a,b=limits(); F=seat(F0,Y,a,b); c0=F[8451].copy(); F=F-np.array([.0125,0,0])*np.exp(-(((F-c0)/np.array([.054,.066,.075]))**2).sum(1))[:,None]; print('nipple from',c0.round(4),'to',F[8451].round(4))
    armfree=(armsF<.5)&(F0[:,1]<1.50); tk=TR[armfree[TR].all(1)]; tk=tk[(F[tk][:,:,0].max(1)>-.02)]; FV,FT=subdivide(F,tk); FN=vnormals(FV,FT); tree=cKDTree(FV); print('form',len(FV),round(time.time()-t0,1))
    # what follows the form, and what keeps to our own shape
    y,x,z=S0[:,1],S0[:,0],S0[:,2]; fr=sm(z,-.02,.04); w=sm(y,.075,.13)*(fr*(1-sm(y,1.245,1.300))+(1-fr)*(1-sm(y,1.17,1.26))); w=np.where(armN,0,w)
    chest=blob([.105,1.275,.12],[.075,.065,.06]); side=sm(x,.135,.165)*sm(y,1.08,1.16); w=w*(1-side); w[GEN]=0
    kneefoot=1-.35*np.exp(-((y-.42)/.04)**2); w*=kneefoot
    # our own shape: softer relief and a thin added layer
    keep=np.clip(sm(V[:,1],1.43,1.49)+np.where(armN,1-sm(V[:,1],.85,.89),0)+1-sm(V[:,1],.07,.11),0,1)**2; S1=fair(S0,.016,keep); soft=S1+.45*(S0-S1); n0=vnormals(soft,T)
    arm=armN*1.; fair1=lambda q,sc:fair(np.c_[q,q,q],sc,np.zeros(len(q)))[:,0]
    add=np.full(len(V),.0035); upper=sm(V[:,1],1.05,1.16); add=np.where(armN,.0022+.0036*upper,add); shoulder=blob([.18,1.40,-.03],[.06,.05,.07]); add=add*(1-.35*shoulder)
    hand=np.where(armN,1-sm(V[:,1],.845,.90),0); foot=1-sm(V[:,1],.065,.13); head=sm(V[:,1],1.40,1.50); cheek=.0018*blob([.045,1.553,.058],[.022,.022,.03]); add*=1-.9*blob([.165,1.235,-.035],[.035,.055,.07]); add=add*(1-hand)*(1-foot)*(1-head)+.0004*hand+.0005*foot+head*(.0006+cheek); add=np.clip(spread_add(add),0,.02)
    smooth_add=add; own=soft+n0*smooth_add[:,None]; print('own shape',round(time.time()-t0,1))
    # the chest: matched by meaning through the fitted man of the same mesh
    M=R['M'].copy(); nip=np.array([.1165,1.279,.122]); nM=M[8451]; mt=TR[(M[TR][:,:,0].max(1)>-.02)&armfree[TR].all(1)]; near=np.where((chest>.02)&~armN)[0]
    g=np.exp(-(((V[near]-nip)/.06)**2).sum(1))[:,None]; q=V[near]-(nip-nM)*g; bi,bw,_=closest_on(q,M,mt); start=np.einsum('nk,nkj->nj',bw,F[mt[bi]])
    P=V; idx=spread_idx=np.random.default_rng(0).permutation(len(V))[:70000]; idx=np.unique(np.r_[idx,near[::2],np.where(region('Umbilicus','Gluteal fold','Inframammary region'))[0]]); from relax import relaxed, border_ids; zone=(cKDTree(V[border_ids()]).query(V)[0]<.034)&~GEN; idx=idx[~GEN[idx]&~zone[idx]]; zi=np.where(zone)[0]
    tgt=own.copy(); ch=(sm(chest,.04,.6)*w)[near][:,None]; tgt[near]=tgt[near]*(1-ch)+start*ch
    g=field.solve(P[idx],tgt[idx],lam=.05,steps=(.032,.016,.008),verbose=False)
    for it,(lam,pull) in enumerate(((.3,.5),(.2,.7),(.12,.9),(.08,1),(.05,1),(.03,1),(.02,1))):
        X=g(V); n=vnormals(X,T); near_,ok=aim(X[idx],n[idx],tree,FV,FN); wi=(w[idx]*ok)[:,None]*pull; cb=(sm(chest[idx],.02,.6)*w[idx])[:,None]; base=X[idx]*cb+own[idx]*(1-cb); t2=base*(1-wi)+near_*wi; c=np.where(ok|(w[idx]<.05),1.,.05)
        g=field.solve(P[idx],t2,c,lam=lam,steps=(.008,),start=g,verbose=False,its=140,tol=5e-4); e=np.linalg.norm(g(P[idx])-t2,axis=1); print(it,'off the form mm: middle',round(np.median(e)*1000,2),'95%',round(np.quantile(e,.95)*1000,2),'matched',round(ok[w[idx]>.5].mean(),3),round(time.time()-t0,1),flush=True)
    R_,_,_=relaxed(g(V)); g=field.solve(np.r_[P[idx],P[zi]],np.r_[t2,R_[zi]],np.r_[c,np.ones(len(zi))],lam=.015,steps=(.008,),start=g,verbose=False); e=np.linalg.norm(g(P[zi])-R_[zi],axis=1); print('between the legs: off mm',round(np.median(e)*1000,2),round(np.quantile(e,.95)*1000,2))
    field.save(g,'/home/user/anat/male/OUT0.npz'); X=g(V); np.save('/home/user/anat/male/skin_f.npy',X)
    from draw import raster; from PIL import Image; c=(224,190,165)
    s=[(X[:],T[~GEN[T].any(1)],c),(X*mx,T[~GEN[T].any(1)][:,::-1],c)]; ims=[raster(s,w_,1000,box=((-.33 if w_!='left' else -.17,0),(.33 if w_!='left' else .19,1.6))) for w_ in ('front','left','back')]
    W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); xx=0
    for i in ims: im.paste(i,(xx,0)); xx+=i.width
    im.save('../q/skin3.png'); print(im.size)
