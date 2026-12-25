# Muscles of a woman: smaller around the bones. Volumes after Janssen et al. 2000 (468 men and women, MRI)
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from bones import *; from scipy.spatial import cKDTree
def vol(v,t): c=v.mean(0); a=v[t]-c; return np.einsum('ij,ij->i',a[:,0],np.cross(a[:,1],a[:,2])).sum()/6
def aim(p):
    z=' '.join(p['p']); n=p['n']
    if 'Fasciae' in z or 'Bursae' in z or 'sheath' in z or 'ligament' in n.lower() or 'retinac' in n.lower() or 'arch' in n.lower() or 'fascia' in n.lower() or 'linea alba' in n.lower(): return None
    if 'lower limb' in z: return .67
    if 'upper limb' in z: return .60
    if 'Muscles of head' in z: return .78
    if 'Muscles of neck' in z: return .66
    if 'pelvis' in z: return None
    if n=='Diaphragm' or 'intercostal' in n or 'Transversus thoracis' in n or 'Subcostal' in n: return None
    return .60
if __name__=='__main__':
    B=field.load('/home/user/anat/male/B.npz'); P,Q,W,N=pairs(); tree=cKDTree(P)
    wall=[p for p in m.parts if p['n']=='Transversalis fascia'][0]; fp,_=sample(m.v(wall),m.t(wall),6000); fp=np.concatenate([fp,fp*A(-1,1,1)]) if wall['x'] else fp; ft=cKDTree(fp)
    M=[]
    for p in m.of('muscle'):
        r=aim(p)
        if r is None or len(m.t(p))==0: continue
        v,t=m.v(p),m.t(p); a=np.linalg.norm(np.cross(v[t[:,1]]-v[t[:,0]],v[t[:,2]]-v[t[:,0]]),axis=1).sum()/2; q,_=sample(v,t,int(np.clip(a*1e4*2.5,40,2600)),seed=p['i'])
        ab='Muscles of abdomen' in ' '.join(p['p']) and p['n']!='Quadratus lumborum muscle'; s=q.copy(); s[:,0]=np.abs(s[:,0])
        d,i=(ft if ab else tree).query(s); b=(fp if ab else P)[i]*np.c_[np.sign(q[:,0])+(q[:,0]==0),np.ones(len(q)),np.ones(len(q))]
        M.append(dict(p=p,r=r,q=q,b=B(b),t=B(q)-B(b),thin=sm(d,.003,.012)[:,None],k=.88,v0=vol(v,t),V=v,T=t,ab=ab))
    print(len(M),'muscles',sum(len(x['q']) for x in M),'points'); g=B
    for it in range(5):
        mp=np.concatenate([x['q'] for x in M]); mq=np.concatenate([x['b']+(1+(x['k']-1)*x['thin'])*x['t'] for x in M])
        g=field.solve(np.r_[P,mp],np.r_[Q,mq],np.r_[W,np.full(len(mp),.35)],steps=(.032,.016,.008) if it==0 else (.008,),lam=.02,start=None if it==0 else g,verbose=False); lo=hi=l0=h0=0
        for x in M:
            x['now']=vol(g(x['V']),x['T'])/x['v0'] if x['v0'] else 1; f=2 if x['p']['x'] else 1
            if 'lower limb' in ' '.join(x['p']['p']): lo+=f*x['now']*x['v0']; l0+=f*x['v0']
            else: hi+=f*x['now']*x['v0']; h0+=f*x['v0']
            if 0<x['now']<3: x['k']=float(np.clip(x['k']*(x['r']/x['now'])**.6,.62,1.1))
        e=np.linalg.norm(g(P)-Q,axis=1)*1000; print(it,'legs',round(lo/l0,3),'upper body',round(hi/h0,3),'bones off mm: middle',round(np.median(e),2),'95%',round(np.quantile(e,.95),2),flush=True)
    for x in sorted(M,key=lambda x:-abs(x['now']-x['r'])*x['v0'])[:14]: print(x['p']['n'],'ml',round(x['v0']*1e6,1),'now',round(x['now'],2),'aim',x['r'],'k',round(x['k'],2))
    V=np.concatenate([m.v(p) for p in m.parts if p['s'] in('muscle','bone','organ','artery')]); V=V[::15]; j=np.linalg.det(g.jac(V)); print('volume factor: min',j.min().round(2),'1%',np.quantile(j,.01).round(2),'median',np.median(j).round(2),'folded',(j<=0).mean())
    field.save(g,'/home/user/anat/male/IN.npz')
