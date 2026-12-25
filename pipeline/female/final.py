import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skin2 import *; from girth import girths, across; from outside import closed; import trimesh
X=np.load('/home/user/anat/male/skin_f.npy'); PT=np.load('/home/user/anat/male/patch.npz'); m=sk.m; J=m.joints
H=X[:,1].max()-X[:,1].min(); o,VV,TT,armt=girths(X,T,N,1.585); print('height',round(H*100,1)); [print(k,v) for k,v in o.items()]
v,t=closed(X,PT); q=trimesh.Trimesh(v,t,process=False); print('volume l',round(abs(q.volume)*1000,1))
