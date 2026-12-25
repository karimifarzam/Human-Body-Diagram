# The skin of a woman: our skin drawn onto MakeHuman's female form, seated on our female skeleton
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from fit import *; import field, pickle, measure as MM, skeleton as sk
from tps import sample, spread, vnormals
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import gaussian_filter1d
mx=np.array([-1,1,1.]); IN=field.load('/home/user/anat/male/IN.npz')
V,T,N=our_skin(); S0=IN(V); F0=pickle.load(open('/home/user/anat/male/mhf.pkl','rb'))['v'][:BODY]
armsF=part_w([x for x in ORD if x.startswith(('upperarm','lowerarm','wrist','finger','metacarpal'))]); armN=np.array([any(k in n for k in ('of arm','of hand','wrist','hand','Palm','bicipital','elbow','Cubital','Radial fov','forearm','Nail')) for n in N])
def lines(v,t,arm,full):
    "front, back of the middle; centre and depth of the leg, at every level"
    tt=t[~arm[t].any(1)]; Y=np.arange(.05,1.50,.01); o=[]
    for y in Y:
        s=MM.section(v,tt,y).reshape(-1,2); s=s[s[:,0]>-.002] if full else s; mid=s[abs(s[:,0])<.010]; leg=s[(s[:,0]>.0)&(s[:,0]<.2)]
        o.append((mid[:,1].max() if len(mid) else np.nan,mid[:,1].min() if len(mid) else np.nan,(leg[:,0].min()+leg[:,0].max())/2,(leg[:,1].min()+leg[:,1].max())/2,leg[:,0].min(),leg[:,0].max(),leg[:,1].min(),leg[:,1].max()))
    return Y,np.array(o)
if __name__=='__main__':
    Y,a=lines(S0,T,armN,False); _,b=lines(F0,TR,armsF>.35,True)
    for i in range(0,len(Y),5): print(Y[i].round(2),'ours',a[i].round(3),'| form',b[i].round(3))
