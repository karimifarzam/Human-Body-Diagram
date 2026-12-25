import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from patch import *; from gap import *; import scipy.sparse as sp, scipy.sparse.linalg as sla
def cot(A,t,uniform):
    n=len(A); I=[];K=[];Wc=[]
    for k in range(3):
        i,j,o=t[:,(k+1)%3],t[:,(k+2)%3],t[:,k]; u,v=A[i]-A[o],A[j]-A[o]; c=np.ones(len(t)) if uniform else np.clip(np.einsum('ij,ij->i',u,v)/np.maximum(np.linalg.norm(np.cross(u,v),axis=1),1e-12),.05,4)/2; I.append(i);K.append(j);Wc.append(c)
    I,K,Wc=map(np.concatenate,(I,K,Wc)); G=sp.coo_matrix((np.r_[Wc,Wc],(np.r_[I,K],np.r_[K,I])),(n,n)).tocsr(); d=np.asarray(G.sum(1)).ravel(); L=sp.diags(d)-G
    ar=np.zeros(n); f=np.linalg.norm(np.cross(A[t[:,1]]-A[t[:,0]],A[t[:,2]]-A[t[:,0]]),axis=1)/6
    for k in range(3): np.add.at(ar,t[:,k],f)
    if uniform: ar[:]=1
    return L,np.maximum(ar,1e-10)
def smooth_patch(X,rows=14):
    b,v,t,_=build(X,rows); nb=len(b); S=T[~GEN[T].any(1)]; near=np.zeros(len(X),bool); near[b]=True
    for _ in range(3): near[np.unique(S[near[S].any(1)])]=True
    ring=S[near[S].all(1)]; ids=np.unique(ring); rm=np.full(len(X),-1); rm[ids]=np.arange(len(ids)); o=len(v)
    A=np.concatenate([v,X[ids]]); t1=np.concatenate([t,rm[ring]+o]); full=np.concatenate([A,A*mx]); tt=np.concatenate([t1,t1[:,::-1]+len(A)]); key=np.round(full/3e-5).astype(int); _,first,inv=np.unique(key,axis=0,return_index=True,return_inverse=True); inv=inv.ravel(); P=full[first]; tt=inv[tt]; tt=tt[(tt[:,0]!=tt[:,1])&(tt[:,1]!=tt[:,2])&(tt[:,0]!=tt[:,2])]
    inner=np.zeros(len(P),bool); inner[inv[np.arange(nb,o)]]=True; inner[inv[len(A)+np.arange(nb,o)]]=True; fixed=~inner; fixed[inv[np.arange(nb)]]=True; fixed[inv[np.arange(o,len(A))]]=True; free=~fixed
    for it in range(9):
        L,ar=cot(P,tt,it<3); K=(L@sp.diags(1/ar)@L).tocsc(); a=K[free][:,free]; r=-K[free][:,fixed]@P[fixed]; s=sla.splu(a.tocsc()); Q=P.copy(); Q[free]=np.stack([s.solve(r[:,k]) for k in range(3)],1); P=.3*P+.7*Q if it else Q
    nn=vnormals(P,tt); i=inv[np.arange(o)]; w,n=P[i].copy(),nn[i]; w[:,0]=np.maximum(w[:,0],0); return b,w,t,n
if __name__=='__main__':
    b,v,t,n=smooth_patch(X); np.savez('/home/user/anat/male/patch.npz',b=b,v=v,t=t,n=n); print(len(v),len(t),v.min(0).round(3),v.max(0).round(3)); mid=v[-len(b):]; print('middle line',mid[::8].round(4).tolist())
    c=(224,190,165); g=(200,170,215); k=T[~GEN[T].any(1)]; k=k[(X[k][:,:,1].min(1)>.62)&(X[k][:,:,1].max(1)<.90)&~armN[k].any(1)]
    ims=[]
    for col in (g,c):
        s=[(X,k,c),(X*mx,k[:,::-1],c),(v,t,col),(v*mx,t[:,::-1],col)]; ims+=[raster(s,'front',560,box=((-.13,.62),(.13,.88))),raster(s,'below',560,box=((-.13,-.15),(.13,.11)))]
    W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); xx=0
    for i in ims: im.paste(i,(xx,0)); xx+=i.width
    im.save('../q/patch.png'); print(im.size)
