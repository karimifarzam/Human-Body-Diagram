import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skin2 import *; from headview import *; X=np.load('/home/user/anat/male/skin_f.npy'); c=(224,190,165)
h=T[(X[T][:,:,1].min(1)>1.30)]; heads('/tmp/claude-0/s/446554240145/scratchpad/q/heads.png',[[(S0,h,c),(S0*mx,h[:,::-1],c)],[(X,h,c),(X*mx,h[:,::-1],c)]])
