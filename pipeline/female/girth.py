import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
import numpy as np, measure as MM
def girths(V,T,N,H,lv=None):
    "V: left half with names N; girths in cm by hull"
    mx=np.array([-1,1,1.]); VV=np.concatenate([V,V*mx]); TT=np.concatenate([T,T[:,::-1]+len(V)])
    arm=np.array([any(k in n for k in ('of arm','of hand','wrist','hand','Palm','bicipital','elbow','Cubital','Radial fov','forearm')) for n in N]); aa=np.r_[arm,arm]; body=TT[~aa[TT].any(1)]; armt=T[arm[T].all(1)]
    o={}; tr=lambda y:MM.trunk(VV,body,y); 
    def best(y0,y1,f): r=[(tr(y),y) for y in np.arange(y0,y1,.008)]; r=[x for x in r if x[0]]; b=f(r,key=lambda x:x[0][0]); return [round(b[0][0]*100,1),round(b[0][1]*100,1),round(b[0][2]*100,1),'@%.2f'%b[1]]
    for k,(a,b,f) in dict(chest=(.70,.755,max),under=(.655,.685,min),waist=(.585,.655,min),hip=(.47,.545,max)).items(): o[k]=best(a*H,b*H,f)
    L=lambda y:MM.limb(V,T[~arm[T].any(1)],y,.02,.2)
    for k,(a,b,f) in dict(thigh=(.40,.445,max),lowthigh=(.30,.31,max),knee=(.26,.275,min),calf=(.18,.24,max),ankle=(.045,.07,min)).items(): r=[L(y*H) for y in np.arange(a,b,.005)]; r=[x for x in r if x]; g=f(r); o[k]=[round(x*100,1) for x in g]
    return o,VV,TT,armt
def across(V,T,a,b,f):
    "girth of a limb across its axis a->b at fraction f"
    import trimesh; u=(b-a)/np.linalg.norm(b-a); c=a+(b-a)*f; s=trimesh.intersections.mesh_plane(trimesh.Trimesh(V,T,process=False),u,c); 
    e=np.cross(u,[0,0,1]); e/=np.linalg.norm(e); g=np.cross(u,e); q=np.stack([(s-c)@e,(s-c)@g],-1); L=MM.loops(q); L=[l for l in L if np.linalg.norm(l.reshape(-1,2).mean(0))<.05 and np.ptp(l.reshape(-1,2),0).max()>.02]
    return round(MM.girth(np.concatenate([l.reshape(-1,2) for l in L]))*100,1) if L else None
