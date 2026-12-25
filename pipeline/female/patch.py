# The skin between the legs of a woman: one smooth, closed piece that joins the border of the man's region
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from gap import *; from draw import raster; from PIL import Image; from scipy.interpolate import CubicSpline
def build(X,rows=14):
    b=border(); B=X[b].copy(); B[0,0]=0; B[-1,0]=0 if V[b[-1],0]<1e-4 else B[-1,0]
    n=vnormals(X,T[~GEN[T].any(1)])[b] # normals of the skin around it
    top,low=B[0],B[-1]
    pts=np.array([top,[0,.7615,.0665],[0,.7500,.0655],[0,.7400,.0600],[0,.7325,.0500],[0,.7275,.0365],[0,.7255,.0210],[0,.7265,.0050],[0,.7295,-.0100],[0,low[1],low[2]]])
    d=np.r_[0,np.cumsum(np.linalg.norm(np.diff(pts,axis=0),axis=1))]; cs=CubicSpline(d,pts); fine=np.linspace(0,d[-1],400); C=cs(fine); C[:,0]=0
    # partner on the middle line for every border point: nearest in depth and height, never going back
    cost=np.abs(B[:,None,2]-C[None,:,2])+.6*np.abs(B[:,None,1]-C[None,:,1]); K=np.zeros(len(B),int); D=np.full(cost.shape,1e9); D[0,0]=0; back=np.zeros(cost.shape,int)
    for i in range(1,len(B)):
        m=np.minimum.accumulate(D[i-1]); arg=np.maximum.accumulate(np.where(D[i-1]==m,np.arange(len(C)),0)); lo=arg; D[i]=cost[i]+m; back[i]=lo
        step=np.maximum(np.arange(len(C))-lo-14,0); D[i]+=step*.0015
    k=len(C)-1; K[-1]=k
    for i in range(len(B)-1,0,-1): k=back[i][k]; K[i-1]=k
    from scipy.ndimage import gaussian_filter1d
    s=gaussian_filter1d(fine[K],2.2,mode='nearest'); s[0]=0; s[-1]=d[-1]; s=np.maximum.accumulate(s); mid=cs(s); mid[:,0]=0
    tang=np.gradient(B,axis=0); tang/=np.linalg.norm(tang,axis=1,keepdims=True)+1e-9; tb=np.cross(n,tang); tb*=np.sign((tb*(mid-B)).sum(1))[:,None]; tb/=np.linalg.norm(tb,axis=1,keepdims=True)+1e-9
    L=np.linalg.norm(mid-B,axis=1)[:,None]; tb=gaussian_filter1d(tb,2,axis=0); tm=np.array([[-1.,0,0]]); r=np.linspace(0,1,rows)[:,None,None]
    h00,h10,h01,h11=2*r**3-3*r**2+1,r**3-2*r**2+r,-2*r**3+3*r**2,r**3-r**2; P=h00*B+h10*L*tb*.8+h01*mid+h11*L*tm*1.1; P[...,0]=np.maximum(P[...,0],0); P[-1,:,0]=0; P[0]=B
    N_=len(B); v=P.reshape(-1,3); t=[]
    for i in range(rows-1):
        for j in range(N_-1): a=i*N_+j; t+= [[a,a+1,a+N_],[a+1,a+N_+1,a+N_]]
    t=np.array(t); a2=np.linalg.norm(np.cross(v[t[:,1]]-v[t[:,0]],v[t[:,2]]-v[t[:,0]]),axis=1); t=t[a2>1e-10]
    nn=vnormals(v,t); 
    if (nn[:N_]*n).sum()<0: t=t[:,::-1]; nn=-nn
    f=np.linspace(1,0,rows)[:,None,None]**2; nb=np.broadcast_to(n,(rows,N_,3)); nn=(nn.reshape(rows,N_,3)*(1-f)+nb*f); nn[-1,:,0]=0; nn/=np.linalg.norm(nn,axis=2,keepdims=True); return b,v,t,nn.reshape(-1,3)
if __name__=='__main__':
    b,v,t,n=build(X); np.savez('/home/user/anat/male/patch.npz',b=b,v=v,t=t,n=n); print(len(v),len(t),v.min(0).round(3),v.max(0).round(3))
    c=(224,190,165); g=(200,170,215); k=T[~GEN[T].any(1)]; k=k[(X[k][:,:,1].min(1)>.62)&(X[k][:,:,1].max(1)<.90)&~armN[k].any(1)]
    ims=[]
    for col in (g,c):
        s=[(X,k,c),(X*mx,k[:,::-1],c),(v,t,col),(v*mx,t[:,::-1],col)]; ims+=[raster(s,'front',560,box=((-.13,.62),(.13,.88))),raster(s,'below',560,box=((-.13,-.15),(.13,.11)))]
    W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); xx=0
    for i in ims: im.paste(i,(xx,0)); xx+=i.width
    im.save('../q/patch.png'); print(im.size)
