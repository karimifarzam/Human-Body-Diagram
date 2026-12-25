import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skin2 import *; import collections
import os; X=np.load('/home/user/anat/male/skin_f.npy') if os.path.exists('/home/user/anat/male/skin_f.npy') else V
def border():
    t=T[GEN[T].all(1)]; e=np.concatenate([t[:,[0,1]],t[:,[1,2]],t[:,[2,0]]]); s=np.sort(e,1); u,c=np.unique(s,axis=0,return_counts=True); b=u[c==1]; nb=collections.defaultdict(list)
    for a,d in b: nb[a].append(d); nb[d].append(a)
    # walk along the side border, from its upper end on the middle to its lower end
    side=[a for a in nb if V[a,0]>1e-4 or any(V[x,0]>1e-4 for x in nb[a])]; ends=[a for a in side if V[a,0]<=1e-4]; ends.sort(key=lambda a:-V[a,1]); path=[ends[0]]; prev=None
    while True:
        n=[x for x in nb[path[-1]] if x!=prev and (V[x,0]>1e-4 or x in ends[1:]) and x not in path]
        if not n: break
        prev=path[-1]; path.append(n[0])
        if path[-1] in ends[1:]: break
    return np.array(path)
if __name__=='__main__':
    for y in (1.10,1.12,1.14,1.15): print(y,[(round(l.reshape(-1,2)[:,0].min(),3),round(l.reshape(-1,2)[:,0].max(),3)) for l in MM.loops(MM.section(X,T,y)) if len(l)>20])
    b=border(); print(len(b)); [print(V[i].round(4),X[i].round(4)) for i in b[::5]]
    from draw import raster; c=(224,190,165); k=T[~GEN[T].any(1)]; k=k[(X[k][:,:,1].min(1)>.60)&(X[k][:,:,1].max(1)<.86)&~armN[k].any(1)]
    F=pickle.load(open('/home/user/anat/male/fstar.pkl','rb')); kf=TR[(F[TR][:,:,1].min(1)>.60)&(F[TR][:,:,1].max(1)<.86)&(armsF[TR].max(1)<.3)]
    ims=[raster([(X,k,c),(X*mx,k[:,::-1],c)],w,560) for w in ('front','below')]+[raster([(F,kf,(170,190,220))],w,560) for w in ('front','below')]
    W=sum(i.width for i in ims); from PIL import Image; im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); xx=0
    for i in ims: im.paste(i,(xx,0)); xx+=i.width
    im.save('../q/gap.png'); print(im.size)
