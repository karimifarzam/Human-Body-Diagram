import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from pelvis import *
from scipy.spatial import cKDTree
from scipy.optimize import least_squares
def sphere(p,w=None):
    c=p.mean(0); f=lambda x:np.linalg.norm(p-x[:3],axis=1)-x[3]; s=least_squares(f,np.r_[c,.024],loss='soft_l1',f_scale=.0005); return s.x[:3],s.x[3]
def head_of_femur(v): # the ball at the upper inner end
    top=v[v[:,1]>v[:,1].max()-.055]; c=top[top[:,0].argmin()]+np.array([.022,0,0])
    for _ in range(12):
        d=np.linalg.norm(top-c,axis=1); q=top[(d<.030)&(top[:,0]<c[0]+.008)]; c,r=sphere(q)
    return c,r
def marks(h,sac,coc,ac):
    "h: left hip bone (x>0). ac: centre of the socket"
    o={}; top=h[:,1].max(); up=h[h[:,1]>ac[1]+.045]
    o['asis']=up[(up[:,2]-.25*abs(up[:,1]-(ac[1]+.075))).argmax()]
    o['crest']=h[h[:,1].argmax()]; o['psis']=up[(-up[:,2]).argmax()]; o['tubercle']=h[h[:,0].argmax()]
    o['tuber']=h[h[:,1].argmin()]
    s=h[h[:,0]<h[:,0].min()+.004]; o['sym top']=s[s[:,1].argmax()]; o['sym low']=s[s[:,1].argmin()]
    p=h[(h[:,2]<ac[2]-.02)&(h[:,1]<ac[1]+.012)&(h[:,1]>ac[1]-.035)]; o['spine']=p[(p[:,0]+.7*p[:,2]).argmin()]
    a=h[(h[:,1]>ac[1]+.02)&(h[:,1]<ac[1]+.045)&(h[:,2]>ac[2])]; o['aiis']=a[a[:,2].argmax()]
    o['socket']=ac
    m=sac[abs(sac[:,0])<.012]; u=m[m[:,1]>sac[:,1].max()-.05]; o['promontory']=u[u[:,2].argmax()]; o['promontory'][0]=0
    l=sac[sac[:,1]>sac[:,1].max()-.05]; o['ala']=l[l[:,0].argmax()]; o['apex']=np.r_[0,m[m[:,1].argmin()][1:]]
    o['tip']=np.r_[0,coc[coc[:,1].argmin()][1:]]
    return o
def sizes(o,name,h=None):
    d=lambda a,b:np.linalg.norm(o[a]-o[b])*100
    r=dict(breadth=2*o['tubercle'][0]*100,inter_asis=2*o['asis'][0]*100,spines=2*o['spine'][0]*100,tubers=2*o['tuber'][0]*100,sockets=2*o['socket'][0]*100,conjugate=d('promontory','sym top'),height=(o['crest'][1]-o['tuber'][1])*100,sacrum_w=2*o['ala'][0]*100,sacrum_l=d('promontory','apex'))
    if h is not None: # inner width of the ring at the brim, angle of the pubic arch
        n=None
        a=o['promontory']; b=o['sym top']; k=np.array([0,-(b-a)[2],(b-a)[1]]); k/=np.linalg.norm(k); d0=(h-a)@k; q=h[(abs(d0)<.004)&(h[:,2]>o['ala'][2]-.0)&(h[:,2]<b[2]-.01)]
        if len(q): r['brim']=2*q[:,0].min()*100
        s=o['sym low']; e=h[(h[:,1]<s[1]-.004)&(h[:,2]<s[2]+.01)]; ang=[]
        for y in np.arange(.006,.035,.004): 
            z=h[abs(h[:,1]-(s[1]-y))<.003]; 
            if len(z): ang.append(np.degrees(np.arctan2(z[:,0].min()-0,y)))
        r['arch']=2*np.median(ang) if ang else 0
    print(name,{k:round(float(v),1) for k,v in r.items()}); return r
if __name__=='__main__':
    m=Male(); H=m.one('Hip bone','bone'); hv,ht=m.v(H),m.t(H); S=m.one('Sacrum','bone'); C=m.one('Coccyx','bone')
    fc,fr=head_of_femur(m.v(m.one('Femur','bone'))); print('our femoral head',fc.round(4),round(fr*2000,1),'mm; pivot',m.joints['femur.l'])
    om=marks(hv,m.v(S),m.v(C),fc); print({k:v.round(3).tolist() for k,v in om.items()}); ho,_=sample(hv,ht,60000); sizes(om,'our man',ho)
    r=ref(); sides=[]
    mid=-.0085
    for s,f in (('L','l'),('R','r')):
        fe=[p for p in parts(f'/home/user/anat/hra/3d-vh-f-knee-{f}.glb') if p[0]==f'VH_F_femur_{s}'][0][2]; g=np.array([1 if s=='L' else -1,1,1.]); 
        mv=lambda v:(v-np.array([mid,0,0]))*g
        c,rad=head_of_femur(mv(fe)); h=mv(r['hip'+s][0]); o=marks(h,mv(r['sacrum'][0]),mv(r['coccyx'][0]),c); print(s,'head',c.round(4),round(rad*2000,1)); print({k:v.round(3).tolist() for k,v in o.items()}); q,_=sample(h,r['hip'+s][1],60000); sizes(o,'scanned '+s,q)
