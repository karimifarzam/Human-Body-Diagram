import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from patch3 import *; import field
X=np.load('/home/user/anat/male/skin_f.npy'); g=field.load('/home/user/anat/male/OUT0.npz')
raw=pathlib.Path('/home/user/anat/raw') if 'pathlib' in globals() else None
import json, pathlib
raw=pathlib.Path('/home/user/anat/raw'); sk=json.load(open(raw/'skin.json')); sv=np.fromfile(raw/'skin_v.f32','<f4').reshape(-1,8); tr=cKDTree(sv[:,:3]); d,i=tr.query(V); print('found',(d<1e-5).mean()); n0=sv[i,3:6]
# warped normal: from two tangents carried along
a=np.where(np.abs(n0[:,[0]])<.7,[[1.,0,0]],[[0,1.,0]]); t1=np.cross(n0,a); t1/=np.linalg.norm(t1,axis=1,keepdims=True); t2=np.cross(n0,t1)
for h in (.004,.008):
    A=g(V+t1*h)-g(V-t1*h); B=g(V+t2*h)-g(V-t2*h); nw=np.cross(A,B); nw/=np.linalg.norm(nw,axis=1,keepdims=True)
    S=T[~GEN[T].any(1)]; f=np.cross(X[S[:,1]]-X[S[:,0]],X[S[:,2]]-X[S[:,0]]); acc=np.zeros((INV.max()+1,3)); [np.add.at(acc,INV[S[:,k]],f) for k in range(3)]; ng=acc[INV]; ng/=np.linalg.norm(ng,axis=1,keepdims=True)+1e-12
    b=border(); db,_=cKDTree(V[b]).query(V); ang=np.degrees(np.arccos(np.clip((nw*ng).sum(1),-1,1))); keep=~GEN&(V[:,0]>1e-3)
    print('h',h,'all skin: median',np.median(ang[keep]).round(1),'95%',np.quantile(ang[keep],.95).round(1))
    for lo,hi in ((0,.0005),(.0005,.004),(.004,.008),(.008,.012),(.012,.016),(.016,.02),(.02,.03),(.03,.05)):
        m=keep&(db>=lo)&(db<hi); print('  from the border',lo*1000,'-',hi*1000,'mm',m.sum(),'angle median',np.median(ang[m]).round(1),'90%',np.quantile(ang[m],.9).round(1))
