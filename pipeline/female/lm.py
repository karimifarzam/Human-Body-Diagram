import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from fit import *; import pickle, measure as MM
def outline(v,t,arms=None):
    "heights of what can be found on any standing body"
    tt=t if arms is None else t[(arms[t]<.35).all(1)]; H=v[:,1].max(); o={}
    n=normals(v,t); mid=abs(v[:,0])<.006
    c=np.where(mid&(v[:,1]>.40*H)&(v[:,1]<.52*H)&(n[:,1]<-.75))[0]; o['crotch']=v[c[v[c,1].argmin()]] if len(c) else None
    Y=np.arange(.42,.80,.005)*H; B=[]
    for y in Y:
        s=MM.section(v,tt,y).reshape(-1,2); s=s[abs(s[:,0])<.19]; f=s[(abs(s[:,0])<.012)]; B.append((s[:,0].max(),f[:,1].max() if len(f) else np.nan,f[:,1].min() if len(f) else np.nan,s[:,1].max(),s[:,1].min()))
    B=np.array(B); return o,Y,B
if __name__=='__main__':
    V,T,N=our_skin(); d=pickle.load(open('/home/user/anat/male/mhf.pkl','rb')); F=d['v'][:BODY]; mx=np.array([-1,1,1.])
    W_=part_w([x for x in ORD if x.startswith(('upperarm','lowerarm','wrist','finger','metacarpal'))])
    armN=np.array([any(k in n for k in ('arm','hand','wrist','digits of hand','Palm','bicipital','elbow','Cubital','Radial fov')) for n in N])*1.
    VV=np.concatenate([V,V*mx]); TT=np.concatenate([T,T[:,::-1]+len(V)]); aa=np.r_[armN,armN]
    om,Ym,Bm=outline(VV,TT,aa); of,Yf,Bf=outline(F,TR,W_); print('crotch man',om['crotch'],'woman',of['crotch'], 'ratio',of['crotch'][1]/om['crotch'][1])
    print('  f    man: y half-breadth front back (mid) | woman'); 
    for i in range(0,len(Ym),4): print(round(Ym[i]/1.709,3), Ym[i].round(3), Bm[i].round(3), '|', Yf[i].round(3), Bf[i].round(3))
