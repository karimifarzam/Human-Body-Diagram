import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skin2 import *; from within import Within; from scipy.spatial import cKDTree
def closed(X,P=None):
    keep=T if P is None else T[~GEN[T].any(1)]; v=[X,X*mx]; t=[keep,keep[:,::-1]+len(X)]; o=2*len(X)
    if P is not None:
        for s in (1,-1): v.append(P['v']*np.array([s,1,1.])); t.append(P['t'][:,::s]+o); o+=len(P['v'])
    return np.concatenate(v),np.concatenate(t)
def depth(v,q): return cKDTree(v).query(q)[0]
if __name__=='__main__':
    m=sk.m; X=np.load('/home/user/anat/male/skin_f.npy'); PT=np.load('/home/user/anat/male/patch.npz')
    for name,(v,t),g in (('man',closed(V),lambda q:q),('woman',closed(X,PT),IN)):
        W=Within(v,t); r=[]; tr=cKDTree(v)
        for p in m.parts:
            if p['s'] in('skin','patch'): continue
            q=m.v(p) if len(m.v(p)) else m.l(p)[:,:3]; q=g(q[::max(1,len(q)//1500)]); o=~W(q); 
            if not o.any(): continue
            d=tr.query(q[o])[0]; r.append((o.mean(),d.max()*1000,p['s'],p['n'],p['d'],q[o][d.argmax()].round(3).tolist()))
        r=[x for x in r if x[1]>.4]; r.sort(key=lambda x:-x[0]*x[1]); print(name,'parts with places outside:',len(r)); [print('  ',round(100*b[0],1),'%',round(b[1],1),'mm',*b[2:]) for b in r[:60]]
