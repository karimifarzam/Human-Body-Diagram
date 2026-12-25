import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from fit import *; from reg_m import both
import pickle, measure as MM
R=pickle.load(open('/home/user/anat/male/mhm.pkl','rb'))
H=1.585
def woman(rest,G=None):
    G=dict(G or R['G']); k=H/np.ptp(rest[:BODY,1]); P,J=pose(rest*k,both(G)); y=P[:BODY,1].min(); t=np.array([0,-y,R['t'][2]]); return P+t,{n:(a+t,b+t) for n,(a,b) in J.items()},k
def report(v,names=True):
    t=TR; v=v[:BODY]; h=np.ptp(v[:,1]); lo=v[:,1].min(); o={}
    g=lambda f:MM.trunk(v,t,lo+f*h)
    noarm=part_w([n for n in ORD if n.startswith(('upperarm','lowerarm','wrist','finger','metacarpal','shoulder'))])
    tt=t[(noarm[t]<.35).all(1)]; g2=lambda y:MM.trunk(v,tt,y)
    ys=np.arange(.44,.80,.01)*h+lo; tab=[(y,)+g2(y) for y in ys if g2(y) is not None]; a=np.array(tab)
    hip=a[(a[:,0]<.56*h)][:,1].max(); waist=a[(a[:,0]>.56*h)&(a[:,0]<.70*h)][:,1].min(); chest=a[(a[:,0]>.68*h)&(a[:,0]<.755*h)][:,1].max(); wb=a[(a[:,0]>.56*h)&(a[:,0]<.70*h)][:,2].min(); hb=a[(a[:,0]<.56*h)][:,2].max()
    leg=lambda f:MM.limb(v,t,lo+f*h,.02,.3)
    th=max(leg(f)[0] for f in (.44,.43,.42)); ca=max(leg(f)[0] for f in (.19,.20,.21,.22,.23)); an=min(leg(f)[0] for f in (.05,.06,.07)); kn=leg(.27)[0]
    vol=MM.volume(v,t)*1000
    return {k:round(float(x),1) for k,x in dict(vol=vol,bmi=vol*.985/h/h,chest=chest*100,waist=waist*100,waistb=wb*100,hip=hip*100,hipb=hb*100,thigh=th*100,knee=kn*100,calf=ca*100,ankle=an*100).items()}
if __name__=='__main__':
    print('man fitted', report(R['M'])); print('target woman: vol 57 bmi 22.5 chest 88 waist 74.5 hip 95 thigh 56 calf 36 (ankle 21)')
    for kw in (dict(),dict(weight=.6),dict(weight=.7),dict(weight=.75),dict(weight=.7,muscle=.6)):
        v,J,k=woman(mh.body('female',**kw)); print(kw, round(k,3), report(v))
    print({n:x[0].round(3).tolist() for n,x in J.items() if n in('upperarm01.L','lowerarm01.L','wrist.L','upperleg01.L','lowerleg01.L','foot.L','neck01','head','clavicle.L')})
    P,Jm=pose(mh.body('male',muscle=R['mu'],weight=R['we'])*R['k'],both(R['G'])); print({n:(x[0]+R['t']).round(3).tolist() for n,x in Jm.items() if n in('upperarm01.L','lowerarm01.L','wrist.L','upperleg01.L','lowerleg01.L','foot.L','neck01','head','clavicle.L')})
