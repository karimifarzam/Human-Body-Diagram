import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skin2 import *; from draw import raster; from PIL import Image
X=np.load('/home/user/anat/male/skin_f.npy'); PT=np.load('/home/user/anat/male/patch.npz'); K=T[~GEN[T].any(1)]; c=(224,190,165)
s=[(X,K,c),(X*mx,K[:,::-1],c),(PT['v'],PT['t'],c),(PT['v']*mx,PT['t'][:,::-1],c)]
ims=[raster(s,w,900,box=((-.33 if w!='left' else -.17,.0),(.33 if w!='left' else .19,1.6))) for w in ('front','left','back')]+[raster([q for q in s[:2]],'front',620,box=((-.2,1.0),(.2,1.4)))]
W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); x=0
for i in ims: im.paste(i,(x,0)); x+=i.width
im.save('../q/skin4.png'); print(im.size)
