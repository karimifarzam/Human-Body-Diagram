# The scanned woman's organs of the pelvis, brought into our female pelvis
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from skeleton import *; from look import parts; import field, trimesh
MID=-.0085; H='/home/user/anat/hra/3d-vh-f-'
def seat(v):
    q=np.asarray(v,float)-A(MID,HV[1],HV[2]); low=1-sm(q[:,1],-.055,.030); return np.c_[q[:,0]*(.845+.05*low),q[:,1]*.935,q[:,2]*.90]@rx(8).T+A(0,HIP_F[1],HIP_F[2])
def organ(f): return {n.replace('VH_F_',''):(seat(v),t) for n,up,v,t in parts(H+f+'.glb')}
def cut(v,t,ax,c):
    n=np.zeros(3); n[ax]=1; o=np.zeros(3); o[ax]=c; return trimesh.intersections.mesh_plane(trimesh.Trimesh(v,t,process=False),n,o)
if __name__=='__main__':
    from PIL import Image, ImageDraw
    IN=field.load('/home/user/anat/male/IN.npz'); X=np.load('/home/user/anat/male/skin_f.npy'); from fit import our_skin; V,T,N=our_skin()
    want=['Hip bone','Sacrum','Coccyx','Vertebra L5','Urinary bladder','Rectum','Sigmoid colon','Prostate','Ileum','Jejunum','Caecum','Seminal gland','Levator ani','Vermiform appendix','Rectus abdominis muscle','Pubococcygeus muscle','Puborectalis muscle','Iliococcygeus muscle','External anal sphincter','Bulbospongiosus muscle','Obturator internus muscle','Piriformis muscle','Coccygeus muscle']
    ours=[p for p in m.parts if (p['n'] in want or p['s'] in('organ',)) and p['v'][1]]
    U=organ('uterus'); BL=organ('urinary-bladder'); OV={**organ('ovary-l'),**organ('ovary-r')}; TU={**organ('fallopian-tube-l'),**organ('fallopian-tube-r')}; RE={}
    def colour(p): 
        n=p['n']; return (150,140,120) if p['s']=='bone' else (190,120,110) if p['s']=='muscle' else {'Urinary bladder':(230,170,40),'Rectum':(150,90,40),'Prostate':(120,60,160),'Sigmoid colon':(180,110,60)}.get(n,(170,190,140))
    def draw(ax,c,box,k=2600):
        a,b={0:(2,1),1:(0,2),2:(0,1)}[ax]; lo,hi=np.array(box[0]),np.array(box[1]); w,h=((hi-lo)*k).astype(int); im=Image.new('RGB',(w,h),'white'); d=ImageDraw.Draw(im)
        def line(s,col,wd):
            for q in s: d.line([((q[0,a]-lo[0])*k,h-(q[0,b]-lo[1])*k),((q[1,a]-lo[0])*k,h-(q[1,b]-lo[1])*k)],fill=col,width=wd)
        line(cut(X,T,ax,c),(0,0,0),1); 
        for p in ours:
            v=IN(m.v(p)); t=m.t(p); line(cut(v,t,ax,c),colour(p),2)
            if p['x']: line(cut(v*A(-1,1,1),t,ax,c),colour(p),2)
        for s,col in ((U,(220,30,120)),(BL,(250,200,0)),(OV,(0,140,220)),(TU,(140,60,220))):
            for n,(v,t) in s.items():
                if 'wall' in n: continue
                line(cut(v,t,ax,c),col,1)
        d.text((4,4),'xyz'[ax]+'=%.3f'%c,fill=(0,0,0)); return im
    ims=[draw(0,0.001,((-.13,.68),(.11,.98))),draw(0,0.022,((-.13,.68),(.11,.98)))]+[draw(1,y,((-.13,-.13),(.13,.11))) for y in (.79,.815,.84,.87)]
    W=sum(i.width for i in ims[:2])+ims[2].width*2; H_=max(ims[0].height,ims[2].height*2); o=Image.new('RGB',(W,H_),'white'); o.paste(ims[0],(0,0)); o.paste(ims[1],(ims[0].width,0)); x0=ims[0].width*2
    for i,q in enumerate(ims[2:]): o.paste(q,(x0+(i%2)*q.width,(i//2)*q.height))
    o.save('../q/pelvis_cut.png'); print(o.size)
    for n in ('Urinary bladder','Prostate','Rectum','Sigmoid colon','Ureter'): 
        for p in m.find(n):
            v=IN(m.v(p)) if p['v'][1] else IN(m.l(p)[:,:3]); print(n,p['d'],p['z'],v.min(0).round(3),v.max(0).round(3))
    for n,(v,t) in {**U,**BL,**OV,**TU}.items(): print(n,v.min(0).round(3),v.max(0).round(3))
    for n in ('Piriformis muscle','Coccygeus muscle'): print(n,[p['s'] for p in m.find(n)])
    print([p['n'] for p in m.parts if p['s']=='muscle' and any('pelvi' in q.lower() or 'perin' in q.lower() for q in p['p'])])
