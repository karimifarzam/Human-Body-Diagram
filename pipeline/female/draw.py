# Plain shaded pictures of meshes, without a graphics card: draw.py out.png view file[:part,part] …
import sys, numpy as np
sys.path.insert(0, '/tmp/claude-0/s/446554240145/scratchpad/fem')
from look import parts
from PIL import Image
COL = [(224,205,180),(214,92,84),(236,170,150),(240,200,110),(120,170,220),(150,200,140),(190,150,210),(230,140,190),(140,210,210),(200,200,200)]
def raster(meshes, view='front', size=900, box=None, alpha=None):
    ax = {'front':(0,1,2,1),'back':(0,1,2,-1),'left':(2,1,0,1),'right':(2,1,0,-1),'top':(0,2,1,1),'below':(0,2,1,-1)}[view]
    P = np.concatenate([m[0] for m in meshes]); a,b,c,s = ax
    lo = P[:,[a,b]].min(0) if box is None else np.array(box[0]); hi = P[:,[a,b]].max(0) if box is None else np.array(box[1])
    k = size/max((hi-lo).max(),1e-9); w,h = (np.ceil((hi-lo)*k).astype(int)+20)
    Z = np.full((h,w), -1e9); img = np.full((h,w,3), 250, float)
    flip = -1 if view in ('back','left','below') else 1
    for v,t,col in meshes:
        u = (v[:,a]-lo[0])*k+10; u = w-u if view in ('back','left') else u; y = h-10-(v[:,b]-lo[1])*k; y = h-y if view=='below' else y; d = v[:,c]*s
        n = np.cross(v[t[:,1]]-v[t[:,0]], v[t[:,2]]-v[t[:,0]]); n /= np.linalg.norm(n,axis=1,keepdims=True)+1e-12
        light = np.zeros(3); light[c]=0.8*s; light[1]+=0.45; light[a]+=0.35*(1 if a!=c else 0); light/=np.linalg.norm(light); sh = 0.35+0.65*np.abs(n@light)
        # points sampled over every triangle, as many as it covers pixels
        A = np.stack([u[t],y[t],d[t]],-1); area = np.abs((A[:,1,0]-A[:,0,0])*(A[:,2,1]-A[:,0,1])-(A[:,2,0]-A[:,0,0])*(A[:,1,1]-A[:,0,1]))/2
        cnt = np.minimum(np.ceil(area*2.5+3).astype(int), 20000); idx = np.repeat(np.arange(len(t)), cnt); r = np.random.default_rng(1).random((len(idx),2)); f = r.sum(1)>1; r[f]=1-r[f]
        p = A[idx,0]+r[:,:1]*(A[idx,1]-A[idx,0])+r[:,1:]*(A[idx,2]-A[idx,0]); X=p[:,0].astype(int); Y=p[:,1].astype(int); ok=(X>=0)&(X<w)&(Y>=0)&(Y<h); X,Y,D,I=X[ok],Y[ok],p[ok,2],idx[ok]
        o=np.argsort(D,kind='stable'); X,Y,D,I=X[o],Y[o],D[o],I[o]; key=Y*w+X; last=np.full(w*h,-1); last[key]=np.arange(len(key)); q=np.nonzero(last>=0)[0]; j=last[q]; better=D[j]>Z.ravel()[q]; q,j=q[better],j[better]
        Z.ravel()[q]=D[j]; img.reshape(-1,3)[q]=np.array(col)*sh[I[j],None]
    return Image.fromarray(img.clip(0,255).astype('u1'))
def gather(args):
    out=[]; k=0
    for a in args:
        f,_,want=a.partition(':')
        for n,up,v,t in parts(f):
            if want and not any(x in n for x in want.split(',')): continue
            out.append((v,t,COL[k%len(COL)])); k+=1
    return out
if __name__=='__main__':
    ms=gather(sys.argv[3:]); ims=[raster(ms,x) for x in sys.argv[2].split(',')]; W=sum(i.width for i in ims); H=max(i.height for i in ims); o=Image.new('RGB',(W,H),'white'); x=0
    for i in ims: o.paste(i,(x,0)); x+=i.width
    o.save(sys.argv[1]); print(o.size)
