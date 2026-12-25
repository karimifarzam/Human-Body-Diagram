# Our man's pelvis -> the scanned woman's pelvis -> the size of a typical woman of 1.585 m
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from pelvis2 import *
import pickle
MID=-.0085
def side(r,s,f):
    g=np.array([1 if s=='L' else -1,1,1.]); mv=lambda v:(v-np.array([MID,0,0]))*g; fl=(lambda t:t) if s=='L' else (lambda t:t[:,::-1])
    fe=[p for p in parts(f'/home/user/anat/hra/3d-vh-f-knee-{f}.glb') if p[0]==f'VH_F_femur_{s}'][0][2]; c,rad=head_of_femur(mv(fe))
    return dict(hip=(mv(r['hip'+s][0]),fl(r['hip'+s][1])),sac=(mv(r['sacrum'][0]),fl(r['sacrum'][1])),coc=(mv(r['coccyx'][0]),fl(r['coccyx'][1])),head=c,rad=rad)
def ring(c,r,n=60): # points on a sphere
    i=np.arange(n)+.5; ph=np.arccos(1-2*i/n); th=np.pi*(1+5**.5)*i; return c+r*np.c_[np.cos(th)*np.sin(ph),np.sin(th)*np.sin(ph),np.cos(ph)]
if __name__=='__main__':
    m=Male(); H=m.one('Hip bone','bone'); S=m.one('Sacrum','bone'); C=m.one('Coccyx','bone'); fem=m.one('Femur','bone')
    fc,fr=head_of_femur(m.v(fem)); om=marks(m.v(H),m.v(S),m.v(C),fc); r=ref(); out=[]
    # one set of points on our bones: the left hip bone, and both halves of the bones in the middle
    ph,nh=sample(m.v(H),m.t(H),9000); ps,ns=sample(m.v(S),m.t(S),6000); pc,nc=sample(m.v(C),m.t(C),1200)
    ih=spread(ph,900); i_s=spread(ps,520); ic=spread(pc,90)
    P=np.concatenate([ph[ih],ps[i_s],pc[ic]]); N0=np.concatenate([nh[ih],ns[i_s],nc[ic]]); K=np.r_[np.zeros(len(ih)),np.ones(len(i_s)),2*np.ones(len(ic))].astype(int)
    for s,f in (('L','l'),('R','r')):
        t=side(r,s,f); tm=marks(t['hip'][0],t['sac'][0],t['coc'][0],t['head']); keys=[k for k in om]
        LP=np.array([om[k] for k in keys]); LQ=np.array([tm[k] for k in keys])
        LP=np.concatenate([LP,LP[[keys.index('ala')]]*mx,ring(fc,fr)]); LQ=np.concatenate([LQ,LQ[[keys.index('ala')]]*mx,ring(t['head'],t['rad'])])
        w=TPS(LP,LQ,1e-3); T=[]
        for k in ('hip','sac','coc'): q,n=sample(*t[k],60000); T.append((cKDTree(q),q,n))
        for lam in (3e-3,1e-3,6e-4,3e-4,2e-4,1e-4,6e-5,4e-5,3e-5):
            X=w(P); eps=1e-4; a=np.cross(N0,[0.,1,0]); a/=np.linalg.norm(a,axis=1,keepdims=True)+1e-9; b=np.cross(N0,a); da=w(P+eps*a)-X; db=w(P+eps*b)-X; n=np.cross(da,db); n/=np.linalg.norm(n,axis=1,keepdims=True)+1e-12; n*=np.sign((np.cross(a,b)*N0).sum(1))[:,None]
            Q=np.zeros_like(P); c=np.zeros(len(P))
            for k in range(3):
                j=np.where(K==k)[0]; tr,q,tn=T[k]; d,i=tr.query(X[j],k=20); s2=np.einsum('nkj,nj->nk',tn[i],n[j]); best=np.argmin(d+np.where(s2>.4,0,1.),1); ii=i[np.arange(len(j)),best]; Q[j]=q[ii]; c[j]=(s2[np.arange(len(j)),best]>.4)*np.exp(-(d[np.arange(len(j)),best]/.012)**2)
            w=TPS(np.concatenate([P,LP]),np.concatenate([Q,LQ]),lam,np.r_[np.maximum(c,1e-4),np.full(len(LP),.15)]); e=np.linalg.norm(w(P)-Q,axis=1)[c>.3]
        print(s,'left over mm: middle',round(np.median(e)*1000,2),'95%',round(np.quantile(e,.95)*1000,2),'matched',round((c>.3).mean(),3)); out.append((w,t['head'],t['rad'],tm))
    ph2=[w(P) for w,_,_,_ in out]; Y=(ph2[0]+ph2[1])/2 # mean of both sides
    # the middle bones must be the same on both sides
    head=(out[0][1]+out[1][1])/2; both=TPS(P,Y,1e-6); pickle.dump(dict(P=P,Y=Y,K=K,head=head),open('/home/user/anat/male/pelvis.pkl','wb'))
    from show import sheet; A=(224,205,180);B=(214,150,120); v,t2=m.v(H),m.t(H)
    X=[(both(v),t2,A),(both(v)*mx,t2[:,::-1],A),(both(m.v(S)),m.t(S),B),(both(m.v(C)),m.t(C),B)]; them=[(r['hipL'][0],r['hipL'][1],A),(r['hipR'][0],r['hipR'][1],A),(*r['sacrum'],B),(*r['coccyx'],B)]
    sheet('../q/pelvis2.png',[X,them],views=('front','left','top','below'),h=560)
    o=marks(both(v),both(m.v(S)),both(m.v(C)),head); q,_=sample(both(v),t2,60000); sizes(o,'ours warped',q)
