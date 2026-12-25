import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from fit import *
import pickle, time
V,T,N=our_skin(); nn=normals(V,T)
mx=np.array([-1,1,1.])
skip=np.isin(N,['Urogenital region','Anal region']); ears=np.isin(N,[x for x in set(N) if any(k in x.lower() for k in ('helix','concha','auric','tragus','scapha','antihelica','triangular fossa','lobule','eminentia','intertragic'))])
keep=~skip&~ears
VV=np.concatenate([V[keep],V[keep]*mx]); NN=np.concatenate([nn[keep],nn[keep]*mx]); tree=cKDTree(VV)
MAIN=['spine05','spine04','spine03','spine02','spine01','neck01','neck02','neck03','head']
SIDE=['clavicle','shoulder01','upperarm01','upperarm02','lowerarm01','lowerarm02','wrist','upperleg01','upperleg02','lowerleg01','lowerleg02','foot']
hands=part_w([n for n in ORD if n.startswith(('finger','metacarpal','wrist'))])>.3; feet=part_w([n for n in ORD if n.startswith(('toe','foot'))])>.3
def first(v): # directions of our man's limbs
    J=mh.joints(v); m=Male().joints; G={}
    def aim(a,b,to,pre=np.eye(3)):
        d=pre@(J[b][0]-J[a][0]); d/=np.linalg.norm(d); to=to/np.linalg.norm(to); x=np.cross(d,to); k=np.dot(d,to); K=np.array([[0,-x[2],x[1]],[x[2],0,-x[0]],[-x[1],x[0],0]]); return (np.eye(3)+K+K@K/(1+k))@pre
    G['clavicle.L']=axis([0,0,1],-5); G['shoulder01.L']=axis([0,0,1],-9)
    u=m['ulna.l']-m['humerus.l']; f=m['carpus.l']-m['ulna.l']
    G['upperarm01.L']=aim('upperarm01.L','lowerarm01.L',u); G['upperarm02.L']=G['upperarm01.L']
    F=aim('lowerarm01.L','wrist.L',f,G['upperarm01.L'])
    G['lowerarm01.L']=axis(f,30)@F; G['lowerarm02.L']=axis(f,60)@F; G['wrist.L']=axis(f,75)@F
    G['upperleg01.L']=aim('upperleg01.L','lowerleg01.L',m['tibia.l']-m['femur.l']); G['upperleg02.L']=G['upperleg01.L']
    G['lowerleg01.L']=aim('lowerleg01.L','foot.L',m['talus.l']-m['tibia.l']); G['lowerleg02.L']=G['lowerleg01.L']; G['foot.L']=np.eye(3)
    return G
def both(G):
    H=dict(G)
    for n,R in G.items():
        if n.endswith('.L'): H[n[:-2]+'.R']=mirror_rot(R)
    return H
def fit_man(rest,its=14,G=None,verbose=True):
    m=Male().joints; G=G or first(rest); k=1.709/np.ptp(rest[:BODY,1]); t=np.zeros(3)
    for it in range(its):
        P,_=pose(rest*k,both(G)); 
        if it==0: t=np.array([0,-P[:BODY,1].min(),-.02])
        P=P[:BODY]+t; n=normals(P,TR)
        d,i=tree.query(P,k=6); far=.06 if it<4 else .035
        q=VV[i]; s=np.einsum('nkj,nj->nk',NN[i],n); best=np.argmax(s-d/.05,1); j=np.arange(BODY); qi=q[j,best]; ni=NN[i[j,best]]; di=d[j,best]
        plane=np.einsum('ij,ij->i',qi-P,ni)[:,None]*ni; near=di<.006; D=np.where(near[:,None],plane,qi-P)
        c=np.where((di<far)&(s[j,best]>.6),1.,0.); c[hands|feet]*=0.02; c[(P[:,1]<.86)&(P[:,1]>.70)&(abs(P[:,0])<.05)]=0
        u=smooth(D,c,max(40*.55**it,.3))
        M=P+u
        if verbose and it%3==0 or it==its-1: print(it,'scale',round(k,4),'error mm',round(1000*np.sqrt(np.average((D**2).sum(1),weights=c)),2),'moved',round(1000*np.sqrt((u[c>.5]**2).sum(1).mean()),2),flush=True)
        if it==its-1: break
        # new rotations and place
        a=P-t; w=c+1e-6
        for b in MAIN+[x+'.L' for x in SIDE]:
            x=part_w([b])*(c>0)
            if b in('wrist.L','foot.L') or x.sum()<8: continue
            A=P-np.average(P,axis=0,weights=x); B=M-np.average(M,axis=0,weights=x); R=rot(A*x[:,None],B)
            if b in MAIN: # only nodding for the parts in the middle
                ang=np.arctan2(R[2,1]-R[1,2],R[1,1]+R[2,2]); R=axis([1,0,0],np.degrees(ang))
            R=axis(*aa(R,.7)); G[b]=R@G.get(b,np.eye(3))
        P2,_=pose(rest*k,both(G)); P2=P2[:BODY]; b=c>0
        mu,mv=P2[b].mean(0),M[b].mean(0); s=np.sum((P2[b]-mu)*(M[b]-mv))/np.sum((P2[b]-mu)**2); k*=1+.6*(s-1)
        P2,_=pose(rest*k,both(G)); t=(M[b]-P2[:BODY][b]).mean(0); t[0]=0
    return dict(G=G,k=k,t=t,P=P,M=M,c=c,err=np.sqrt(np.average((D**2).sum(1),weights=c)),shape=np.sqrt((u[(c>.5)]**2).sum(1).mean()))
def aa(R,f=1.):
    a=np.arccos(np.clip((np.trace(R)-1)/2,-1,1))
    if a<1e-6: return [1,0,0],0.
    v=np.array([R[2,1]-R[1,2],R[0,2]-R[2,0],R[1,0]-R[0,1]])/(2*np.sin(a)); return v,np.degrees(a)*f
if __name__=='__main__':
    t0=time.time(); best=None
    for mu,we in ((.5,.5),(.6,.65),(.7,.7),(.65,.75),(.75,.6)):
        r=fit_man(mh.body('male',muscle=mu,weight=we),its=9,verbose=False); print(mu,we,'k',round(r['k'],4),'err',round(r['err']*1000,2),'shape',round(r['shape']*1000,2),round(time.time()-t0),flush=True)
        if best is None or r['shape']<best[0]: best=(r['shape'],mu,we,r['G'])
    _,mu,we,G=best; r=fit_man(mh.body('male',muscle=mu,weight=we),its=16); r['mu'],r['we']=mu,we
    pickle.dump(r,open('/home/user/anat/male/mhm.pkl','wb')); print('best',mu,we,round(time.time()-t0))
