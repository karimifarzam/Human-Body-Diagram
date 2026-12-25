import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
import numpy as np
from draw import raster
from PIL import Image
def turned(v,deg,c=(0,1.45,0)):
    a=np.radians(deg); x=v-np.array(c); return np.c_[np.cos(a)*x[:,0]+np.sin(a)*x[:,2],x[:,1],-np.sin(a)*x[:,0]+np.cos(a)*x[:,2]]
def heads(out,sets,h=620,box=((-.105,-.13),(.105,.15)),angles=(0,-40,-89)):
    ims=[]
    for s in sets:
        for a in angles: ims.append(raster([(turned(v,a),t,c) for v,t,c in s],'front',h,box=box if a else ((-.09,-.13),(.09,.15))))
    W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); x=0
    for i in ims: im.paste(i,(x,0)); x+=i.width
    im.save(out); print(im.size)
