# Every bone of our man as it is in a typical woman of 1.585 m. Gives a map per bone.
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
import numpy as np, pickle
from tps import *; from male import Male
from scipy.interpolate import PchipInterpolator, CubicSpline
m=Male(); J=m.joints; A=lambda *x:np.array(x,float)
def rx(d): c,s=np.cos(np.radians(d)),np.sin(np.radians(d)); return A([1,0,0],[0,c,-s],[0,s,c])
def rz(d): c,s=np.cos(np.radians(d)),np.sin(np.radians(d)); return A([c,-s,0],[s,c,0],[0,0,1])
def turn(a,b):
    a=a/np.linalg.norm(a); b=b/np.linalg.norm(b); x=np.cross(a,b); k=a@b; K=A([0,-x[2],x[1]],[x[2],0,-x[0]],[-x[1],x[0],0]); return np.eye(3)+K+K@K/(1+k)
sm=lambda x,a,b:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
# ---- pelvis
HIP_M,HIP_F=A(.0836,.8605,-.005),A(.0862,.807,-.003); CROSS=.885
pel=pickle.load(open('/home/user/anat/male/pelvis.pkl','rb')); PW=TPS(pel['P'],pel['Y'],1e-6); HV=pel['head']
def pelvis(v):
    v=np.asarray(v,float); s=np.sign(v[:,0]); q=PW(v)-A(0,HV[1],HV[2]) # the scanned woman, seen from between her hips
    # plate of the first sacral vertebra: a little steeper than hers
    top=np.exp(-((q[:,1]-.112)/.022)**2)*np.exp(-(q[:,0]/.05)**2); q=q.copy(); q[:,1]+=top*np.interp(q[:,2],[-.075,-.055,-.020,-.005],[.004,.004,-.005,-.005]); 
    low=1-sm(q[:,1],-.055,.030)
    q=np.c_[q[:,0]*(.845+.05*low),q[:,1]*.935,q[:,2]*.90]@rx(8).T
    o=q+A(0,HIP_F[1],HIP_F[2])
    # the sockets keep the shape of ours, so that the heads fit
    d=np.linalg.norm(np.c_[abs(v[:,0]),v[:,1:]]-HIP_M,axis=1); w=(1-sm(d,.027,.046))[:,None]; c=np.where(v[:,:1]>=0,1,-1)*A(1,0,0)*HIP_F[0]+A(0,*HIP_F[1:]); cm=np.where(v[:,:1]>=0,1,-1)*A(1,0,0)*HIP_M[0]+A(0,*HIP_M[1:])
    return o*(1-w)+w*(c+CROSS*(v-cm))
# ---- trunk: heights, line of the vertebral bodies, breadth and depth
def bodies():
    r=[]
    for n in ['Vertebra L%d'%i for i in (5,4,3,2,1)]+['Vertebra T%d'%i for i in range(12,0,-1)]+['Vertebra C%d'%i for i in (7,6,5,4,3)]:
        v=m.v(m.one(n,'bone')); a=v[abs(v[:,0])<.009]; f=a[:,2].max(); dep=.032 if 'L' in n else .027 if n[10:] in('9','10','11','12') and 'T' in n else .023 if 'T' in n else .015
        b=a[a[:,2]>f-dep]; r.append((n,(b[:,1].max()+b[:,1].min())/2,f-dep/2))
    return r
BD=bodies(); ys=np.array([b[1] for b in BD]); zs=np.array([b[2] for b in BD])
s1=np.array([.0,.961,-.020]); ys=np.r_[s1[1],ys]; zs=np.r_[s1[2],zs]
ZM=PchipInterpolator(ys,zs); 
S1F=None
def setup():
    global S1F,YF,ZF,TILT
    S1F=pelvis(s1[None])[0]
    # heights: plate of the sacrum, first thoracic vertebra, neck, ear
    hy=[.80,s1[1],1.010,1.12,1.433,1.470,1.535,1.577,1.72]; f=S1F[1]; t1=1.3225; k=(t1-f)/(1.433-s1[1])
    hf=[f-(s1[1]-.80)*.9,f,f+(1.010-s1[1])*(k+.01),f+(1.12-s1[1])*(k+.005),t1,t1+.037*.96,1.4185,1.459,1.459+.143*.965]
    YF=PchipInterpolator(hy,hf)
    # depth of the line: a woman's back is hollower in the loins
    zr=-.003; line=zr+.92*(zs+.005); loin=np.interp(ys,[.961,.985,1.05,1.12,1.20,1.32,1.55],[0,.001,.004,.002,-.001,0,0]); line=line+loin; line[0]=S1F[2]; line[1]=.5*line[1]+.5*(S1F[2]+.92*(zs[1]-zs[0])+.001)
    ZF=PchipInterpolator(ys,line)
    e=.004; TILT=lambda y:np.arctan2(ZF(y+e)-ZF(y-e),YF(y+e)-YF(y-e))-np.arctan2(ZM(y+e)-ZM(y-e),2*e)
setup()
KX=lambda y:np.interp(y,[.95,1.06,1.16,1.30,1.45,1.55],[.89,.885,.89,.90,.885,.90]); KZ=lambda y:np.interp(y,[.95,1.05,1.20,1.40,1.55],[.89,.90,.915,.905,.90])
def trunk(v,tilt=1.):
    v=np.asarray(v,float); y=np.clip(v[:,1],ys[0],ys[-1]); d=v[:,2]-ZM(y); a=TILT(y)*tilt*np.exp(-(np.abs(d)/.09)**2)
    return np.c_[v[:,0]*KX(y),YF(np.clip(v[:,1],.80,1.72))-np.sin(a)*KZ(y)*d,ZF(y)+np.cos(a)*KZ(y)*d]
# ---- head: turned with the ear at the centre
EAR_M=A(0,1.577,.004); 
EAR_F=A(0,1.459,ZF(1.50)+(EAR_M[2]-ZM(1.50))*.95)
def face(v):
    "what differs beyond size: nose, brow, forehead; in the coordinates of our man"
    v=np.asarray(v,float); x,y,z=v[:,0],v[:,1],v[:,2]; o=np.zeros_like(v); g=lambda a,c,r:np.exp(-((a-c)/r)**2)
    nose=g(x,0,.020)*sm(y,1.530,1.552)*(1-sm(y,1.592,1.612)); up=np.maximum(z-.088,0); o[:,2]-=nose*up*.24; o[:,0]-=nose*x*.14*sm(z,.080,.100); o[:,1]+=nose*.0022*sm(z,.095,.115)
    o[:,2]-=.0016*g(y,1.586,.010)*g(x,0,.010)*sm(z,.085,.100)            # the hump of the bridge
    o[:,2]-=.0022*g(y,1.612,.011)*g(np.abs(x),.022,.020)*sm(z,.06,.09)   # brow ridge
    o[:,2]+=.0026*g(y,1.648,.020)*g(x,0,.045)*sm(z,.04,.08)              # rounder forehead
    o[:,2]+=.0016*g(y,1.5305,.0095)*g(x,0,.024)*sm(z,.075,.09)          # lips
    o[:,0]-=np.sign(x)*.0022*g(y,1.530,.022)*g(np.abs(x),.047,.022)*sm(z,-.02,.03)  # jaw
    o[:,2]-=.0012*g(y,1.512,.012)*g(x,0,.02)*sm(z,.07,.085)
    return o
def skull(v): v=np.asarray(v,float); return EAR_F+(v+face(v)-EAR_M)*A(.957,.965,.951)
def jaw(v): # narrower and a little shorter
    v=np.asarray(v,float); q=v+face(v)-A(0,1.566,.008); return skull(A(0,1.566,.008)[None])+q*A(.957*.965,.965*.965,.951*.985)
LAR_M=A(0,1.480,.010); 
def larynx(v): c=trunk(A(0,1.483,-.012)[None])[0]+A(0,0,.0195); return c+(np.asarray(v)-LAR_M)*A(.84,.83,.80)
def hyoid(v): c=trunk(A(0,1.500,-.012)[None])[0]+A(0,.001,.028); return c+(np.asarray(v)-A(0,1.500,.020))*A(.88,.9,.87)
# ---- arm
SH_M=J['humerus.l']; SH_F=trunk(SH_M[None])[0]; EL_M=(J['ulna.l']+J['radius.l'])/2*A(1,1,1); WR_M=J['carpus.l']; CARRY=6
def shaft(a,b,af,bf,k,spin=np.eye(3)): # stretch along the bone, k across
    u=(b-a)/np.linalg.norm(b-a); L=np.linalg.norm(bf-af)/np.linalg.norm(b-a); R=spin@turn(b-a,bf-af)
    return lambda v:(lambda q:af+((q@u)[:,None]*u*L+(q-(q@u)[:,None]*u)*k)@R.T)(np.asarray(v,float)-a)
EL_F=SH_F+.925*(rz(3.4)@(EL_M-SH_M)); hum=shaft(SH_M,EL_M,SH_F,EL_F,.875)
WR_F=EL_F+.905*(rz(CARRY)@(WR_M-EL_M)); fore=shaft(EL_M,WR_M,EL_F,WR_F,.875)
hu=(J['pp3.l']-WR_M); hu/=np.linalg.norm(hu)
def hand(v): q=np.asarray(v,float)-WR_M; a=(q@hu)[:,None]*hu; return WR_F+(a*.937+(q-a)*.885)@rz(CARRY).T
# ---- leg
KN_M,AN_M=J['tibia.l'],J['talus.l']; KN_F,AN_F=A(.0745,.432,-.0245),A(.0685,.0623,-.0365)
fem=shaft(HIP_M,KN_M,HIP_F,KN_F,CROSS); tib=shaft(KN_M,AN_M,KN_F,AN_F,.885)
pat=lambda v:fem(np.asarray(v,float))
def foot(v): return AN_F+(np.asarray(v,float)-AN_M)*A(.91,.88,.908)
def kind(p):
    n,z=p['n'],' '.join(p['p']+[p['n']])
    if n in('Hip bone','Sacrum','Coccyx'): return pelvis
    if n=='Mandible' or n.startswith('Lower ') : return jaw
    if n=='Hyoid bone': return hyoid
    if 'Laryngeal' in z: return larynx
    if 'Cranium' in z or 'Nasal cart' in z or n.startswith('Upper '): return skull
    if 'Vertebral column' in z or 'Thoracic skeleton' in z or n in('Clavicle','Scapula'): return trunk
    if n=='Humerus': return hum
    if n in('Radius','Ulna'): return fore
    if 'of hand' in n or 'metacarpal' in n or n.split()[0] in('Capitate','Hamate','Lunate','Pisiform','Scaphoid','Trapezium','Trapezoid','Triquetrum'): return hand
    if n=='Femur': return fem
    if n=='Patella': return pat
    if n in('Tibia','Fibula'): return tib
    if 'foot' in z: return foot
    raise KeyError(n)
if __name__=='__main__':
    print('S1',S1F.round(4),'ear',EAR_F.round(4),'shoulder',SH_F.round(4),'elbow',EL_F.round(4),'wrist',WR_F.round(4))
    from show import sheet; mx=A(-1,1,1); a,b=[],[]
    for p in m.of('bone'):
        v,t=m.v(p),m.t(p); c=(224,205,180) if p['x'] else (222,180,150)
        for s,out in ((v,a),(kind(p)(v),b)):
            out.append((s,t,c)); 
            if p['x']: out.append((s*mx,t[:,::-1],c))
    lo=min(x[0][:,1].min() for x in b); print('woman: bones from',round(lo,4),'to',round(max(x[0][:,1].max() for x in b),4))
    ims=[]; from draw import raster; from PIL import Image
    for s in (a,b):
        for v in ('front','left','back'): 
            ax={'front':0,'left':2,'back':0}[v]; X=np.concatenate([q[0] for q in s]); ims.append(raster(s,v,1000,box=((-.36 if ax==0 else -.16,0),(.36 if ax==0 else .16,1.72))))
    W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); x=0
    for i in ims: im.paste(i,(x,0)); x+=i.width
    im.save('/tmp/claude-0/s/446554240145/scratchpad/q/skel.png'); print(im.size)
