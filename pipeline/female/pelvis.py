import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from tps import *; from look import parts; from male import Male
import measure as MM, trimesh
mx=np.array([-1,1,1.])
def ref():
    P=parts('/home/user/anat/hra/3d-vh-f-pelvis.glb'); g={n:(v,t) for n,_,v,t in P}
    def join(k): V=[];T=[];o=0
    out={}
    for side in 'LR':
        V=[];T=[];o=0
        for n in ('ilium','ischium','pubis'):
            v,t=g[f'VH_F_{n}_compact_bone_{side}']; V.append(v);T.append(t+o);o+=len(v)
        out['hip'+side]=(np.concatenate(V),np.concatenate(T))
    out['sacrum']=g['VH_F_sacrum']; out['coccyx']=g['VH_F_coccyx']; return out
def info(hipL,hipR,sac,name):
    "sizes of a pelvis, each given as vertices; x to the left, y up, z to the front"
    a=np.concatenate([hipL,hipR]); br=np.ptp(a[:,0]); ht=np.ptp(a[:,1])
    asis=[h[(h[:,2]).argmax()] for h in (hipL[hipL[:,1]>hipL[:,1].max()-.09],hipR[hipR[:,1]>hipR[:,1].max()-.09])]
    print(name,'breadth',round(br*100,1),'height',round(ht*100,1),'ASIS',[x.round(3).tolist() for x in asis],'inter-ASIS',round(np.linalg.norm(asis[0]-asis[1])*100,1))
if __name__=='__main__':
    r=ref(); info(r['hipL'][0],r['hipR'][0],r['sacrum'][0],'woman scanned')
    m=Male(); h=m.one('Hip bone','bone'); v=m.v(h); info(v,v*mx,None,'our man')
    from show import sheet; t=m.t(h); s=m.one('Sacrum','bone'); c=m.one('Coccyx','bone'); A=(224,205,180);B=(214,150,120)
    ours=[(v,t,A),(v*mx,t[:,::-1],A),(m.v(s),m.t(s),B),(m.v(c),m.t(c),B)]; them=[(*r['hipL'],A),(*r['hipR'],A),(*r['sacrum'],B),(*r['coccyx'],B)]
    sheet('../q/pelvis.png',[ours,them],views=('front','left','top','below'),h=560)
