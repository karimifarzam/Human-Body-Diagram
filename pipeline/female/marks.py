import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from tune import *
def nearest(P,q,ok=None):
    d=np.linalg.norm(P-np.array(q),axis=1); 
    if ok is not None: d=np.where(ok,d,9)
    return int(d.argmin())
def vertices(M): # the open mesh's vertices at landmarks of our man
    m=Male(); j=m.joints; n=normals(M,TR); mid=abs(M[:,0])<.004; arms=part_w([x for x in ORD if x.startswith(('upperarm','lowerarm','wrist','finger','metacarpal'))])>.3
    legs=part_w([x for x in ORD if x.startswith(('upperleg','lowerleg','foot','toe'))])
    o={}
    o['crotch']=int(np.where(mid&(M[:,1]>.65)&(M[:,1]<.82)&(n[:,1]<-.5),M[:,1],9).argmin())
    o['navel']=nearest(M,[0,1.018,.116]); o['nipple']=8451
    o['c7']=nearest(M,[0,1.445,-.10],mid&(n[:,2]<0)); o['notch']=nearest(M,[0,1.40,.06],mid&(n[:,2]>0))
    o['acromion']=nearest(M,[.185,1.425,-.03],n[:,1]>.5); o['patella']=nearest(M,[.083,.445,.03],n[:,2]>.7); o['malleolus lat']=nearest(M,[.112,.062,-.045],n[:,0]>.6); o['malleolus med']=nearest(M,[.04,.075,-.03],n[:,0]<-.6)
    o['trochanter']=nearest(M,[.18,.86,-.02],n[:,0]>.7); o['elbow lat']=nearest(M,[.262,1.10,-.03],arms); o['wrist lat']=nearest(M,[.295,.86,.02]); o['sacrum']=nearest(M,[0,.95,-.12],mid&(n[:,2]<0)); o['T7']=nearest(M,[0,1.28,-.13],mid&(n[:,2]<0)); o['L3']=nearest(M,[0,1.04,-.09],mid&(n[:,2]<0)); o['vertex']=int(M[:,1].argmax()); o['waist side']=nearest(M,[.145,1.075,0],~arms&(n[:,0]>.7)); o['chest side']=nearest(M,[.16,1.24,0],~arms&(n[:,0]>.7)); o['iliac side']=nearest(M,[.155,.985,0],~arms&(n[:,0]>.6))
    return o
if __name__=='__main__':
    M=R['M']; d=pickle.load(open('/home/user/anat/male/mhf.pkl','rb')); F=d['v'][:BODY]; o=vertices(M)
    AN=dict(crotch=.925,navel=.928,nipple=.907,c7=.920,notch=.924,acromion=.927,patella=.919,trochanter=.938,vertex=.927); AN['malleolus lat']=.861; XW=dict(acromion=.879,trochanter=1.023)
    for n,i in o.items(): print(f"{n:14s} man {M[i].round(3)}  woman {F[i].round(3)}  y ratio {F[i][1]/M[i][1]:.3f} survey {AN.get(n,'')}   x ratio {F[i][0]/M[i][0] if M[i][0]>.02 else 0:.3f} {XW.get(n,'')}")
