import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from export import *
IN_=quantised(F.load('/home/user/anat/male/IN.npz')); OUT=quantised(F.load('/home/user/anat/male/OUT.npz'))
def unit_(a): return a/np.maximum(np.linalg.norm(a,axis=1,keepdims=True),1e-12)
def frame(n):
    a=np.where(np.abs(n[:,1:2])<.8,np.array([[0,1.,0]]),np.array([[1.,0,0]])); u=unit_(np.cross(a,n)); return u,np.cross(n,u)
def one(g,p,n,h): u,w=frame(n); q=g(p); return unit_(np.cross(g(p+h*u)-q,g(p+h*w)-q))
def two(g,p,n,h): u,w=frame(n); return unit_(np.cross(g(p+h*u)-g(p-h*u),g(p+h*w)-g(p-h*w)))
def ang(a,b): return np.degrees(np.arccos(np.clip((a*b).sum(1),-1,1)))
X=OUT(V); ok=~GEN; K=T[~GEN[T].any(1)]; true=vnormals(X,K); base=vnormals(V,K); i=np.where(ok&(np.linalg.norm(true,axis=1)>.5))[0][::3]
# compare what the field does to the normals with what it does to the surface itself, so the mesh's own normals cancel out
for h in (.001,.002,.004,.006,.008):
    a=ang(one(OUT,V[i],base[i],h),true[i]); b=ang(two(OUT,V[i],base[i],h),true[i]); print('skin h',h*1000,'one-sided: median',a.mean().round(2),'95%',np.quantile(a,.95).round(2),'99.5%',np.quantile(a,.995).round(1),'worst',a.max().round(0),'| both sides:',b.mean().round(2),np.quantile(b,.95).round(2),np.quantile(b,.995).round(1),b.max().round(0))
m=sk.m; P,Q=[],[]
for p in m.parts:
    if p['s'] in('muscle','bone') and p['v'][1]: v=m.v(p); t=m.t(p); P.append((v,vnormals(v,t),vnormals(IN_(v),t)))
v,n,tr=(np.concatenate([x[k] for x in P])[::7] for k in range(3)); k=np.linalg.norm(tr,axis=1)>.5; v,n,tr=v[k],n[k],tr[k]
for h in (.001,.002,.004,.006,.008):
    a=ang(one(IN_,v,n,h),tr); b=ang(two(IN_,v,n,h),tr); print('inside h',h*1000,'one-sided: mean',a.mean().round(2),'95%',np.quantile(a,.95).round(2),'99.5%',np.quantile(a,.995).round(1),'worst',a.max().round(0),'| both sides:',b.mean().round(2),np.quantile(b,.95).round(2),np.quantile(b,.995).round(1),b.max().round(0))
