# Vessels and a nerve that end in the man's outer organs: here they end under the skin of the vulva
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from adnexa import *; from outside import closed; from within import Within; from fit import our_skin
_s={}
def skin():
    if not _s:
        V,T,N=our_skin(); X=np.load('/home/user/anat/male/skin_f.npy'); PT=np.load('/home/user/anat/male/patch.npz'); v,t=closed(X,PT); _s.update(v=v,t=t,W=Within(v,t),k=cKDTree(v),n=vnormals(v,t)); w=trimesh.Trimesh(v,t,process=False); _s['n']=_s['n'] if w.volume>0 else -_s['n']
    return _s
def depth(q):
    "how far under the skin (negative: outside)"
    s=skin(); d,_=s['k'].query(q); return np.where(s['W'](q),d,-d)
def tuck(l,least=.0045,rounds=60):
    "a run of points pressed in until all of it lies under the skin"
    s=skin(); q=l[:,:3].copy(); d=np.r_[0,np.cumsum(np.linalg.norm(np.diff(q,axis=0),axis=1))]; n=max(8,int(d[-1]/.0025)); g=np.linspace(0,d[-1],n); q=np.stack([np.interp(g,d,q[:,k]) for k in range(3)],1); r=np.interp(g,d,l[:,3]); keep=depth(q)>least; q0=q.copy()
    for _ in range(rounds):
        e=depth(q); bad=e<least
        if not bad.any(): break
        dd,i=s['k'].query(q[bad],k=6); nn=unit(s['n'][i].mean(1)); q[bad]-=nn*np.clip(least-e[bad],.0002,.002)[:,None]
        mv=q-q0; f=gaussian_filter1d(mv,1.2,axis=0,mode='nearest'); q=q0+np.where(bad[:,None],mv,f)
    return np.c_[q,r]
EXTERNAL=('Superficial external pudendal artery','Deep external pudendal artery','External pudendal veins','Genital branch of genitofemoral nerve')
def ends():
    for n in EXTERNAL:
        for p in m.find(n):
            OWN.add(n); ls=[]
            for l in runs(p):
                l=np.c_[IN(l[:,:3]),l[:,3]]; low=l[:,1]>.7400 # what ran on into the scrotum stops in the labium
                if not low.all():
                    k=np.where(low)[0]; l=l[k[0]:k[-1]+1]
                if len(l)>2: ls.append(tuck(l))
            print(n,[(len(a),round(float(depth(a[:,:3]).min()*1000),1)) for a in ls]); line(n,ls,p['s'],p['m'],p['d'],p['x'],p['p'])
if __name__=='__main__':
    everything(); ends(); B=[]
    for p in PARTS:
        q=p['v'] if len(p['v']) else np.concatenate(p['l'])[:,:3]; d=depth(q)
        if d.min()<.0012: B.append((round(float(d.min()*1000),1),round(float((d<.0012).mean()*100),1),p['n'],p['z'],q[d.argmin()].round(3).tolist()))
    print('close to the skin or outside:'); [print('  ',*b) for b in sorted(B)]
    for n in ('Internal pudendal artery','Internal pudendal vein','Pudendal nerve','Superomedial superficial inguinal nodes','Superficial lymphatic vessels of lower trunk','Superficial lymphatic vessels of lower limb','Perineal fascia','Gracilis muscle','Adductor longus','Fascia lata','Ilio-inguinal nerve'):
        for p in m.find(n):
            q=IN(m.v(p) if p['v'][1] else m.l(p)[:,:3]); d=depth(q); print('common',n,p['d'],'least depth mm',round(float(d.min()*1000),1),'outside %',round(float((d<0).mean()*100),2),q[d.argmin()].round(3))
