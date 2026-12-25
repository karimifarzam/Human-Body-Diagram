import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skeleton import *; import field
def pairs():
    P,Q,W,N=[],[],[],[]
    for p in m.of('bone'):
        if len(m.t(p))==0: continue
        v,t=m.v(p),m.t(p); a=np.linalg.norm(np.cross(v[t[:,1]]-v[t[:,0]],v[t[:,2]]-v[t[:,0]]),axis=1).sum()/2; q,_=sample(v,t,int(np.clip(a*1e4*6,60,3500)),seed=p['i']); f=kind(p)(q); P.append(q);Q.append(f);W.append(np.ones(len(q)));N+= [p['n']]*len(q)
    return np.concatenate(P),np.concatenate(Q),np.concatenate(W),np.array(N)
if __name__=='__main__':
    P,Q,W,N=pairs(); print(len(P)); 
    for lam in (.02,):
        g=field.solve(P,Q,W,lam=lam); e=np.linalg.norm(g(P)-Q,axis=1)*1000
        names=np.unique(N); worst=sorted([(np.quantile(e[N==n],.9),n) for n in names],reverse=True)[:14]; print([(round(float(a),1),str(b)) for a,b in worst])
    field.save(g,'/home/user/anat/male/B.npz')
    V=np.concatenate([m.v(p) for p in m.parts if p['s'] in('muscle','bone','organ')]); V=V[::15]; j=np.linalg.det(g.jac(V)); print('volume factor inside: min',j.min().round(2),'1%',np.quantile(j,.01).round(2),'median',np.median(j).round(2),'max',j.max().round(2),'folded',(j<=0).mean())
