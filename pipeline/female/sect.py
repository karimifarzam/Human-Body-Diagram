# Cross-sections of the small pelvis, with a grid in cm
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from org import *; from PIL import Image, ImageDraw
IN=field.load('/home/user/anat/male/IN.npz'); mx=A(-1,1,1)
HIDE={'Testis','Epididymis','Ductus deferens','Seminal gland','Prostate','Ejaculatory duct','Glans penis','Corpus cavernosum of penis','Corpus spongiosum of penis','Urethra','Urinary bladder'}
COLS={'bone':(150,140,120),'joint':(90,120,200),'muscle':(200,110,100),'organ':(60,150,70),'deep':(120,190,190),'fascia':(210,210,210),'skin':(0,0,0)}
_c={}
def common(sys_=('bone','joint','muscle','organ','deep')):
    if 'c' not in _c:
        o=[]
        for p in m.parts:
            if p['s'] not in sys_ or not p['v'][1] or p['n'] in HIDE: continue
            v=m.v(p); 
            if v[:,1].min()>1.02 or v[:,1].max()<.70: continue
            v=IN(v); t=m.t(p); o.append((p,v,t)); 
            if p['x']: o.append((p,v*mx,t))
        _c['c']=o
    return _c['c']
def patch():
    z=np.load('/home/user/anat/male/patch.npz'); X=np.load('/home/user/anat/male/skin_f.npy'); from fit import our_skin; V,T,N=our_skin(); G=np.isin(N,['Urogenital region']); T=T[~G[T].any(1)]; return [(X,T),(X*mx,T),(z['v'],z['t']),(z['v']*mx,z['t'])]
def view(ax,c,box,k,own=(),labels=True,skin=None):
    a,b={0:(2,1),1:(0,2),2:(0,1)}[ax]; lo,hi=np.array(box[0]),np.array(box[1]); w,h=((hi-lo)*k).astype(int); im=Image.new('RGB',(w,h),'white'); d=ImageDraw.Draw(im); P=lambda q:((q[a]-lo[0])*k,h-(q[b]-lo[1])*k)
    for g in np.arange(np.ceil(lo[0]*100),hi[0]*100): d.line([((g/100-lo[0])*k,0),((g/100-lo[0])*k,h)],fill=(236,236,236) if g%5 else (205,205,205)); d.text(((g/100-lo[0])*k+1,h-11),str(int(g)),fill=(150,150,150))
    for g in np.arange(np.ceil(lo[1]*100),hi[1]*100): y=h-(g/100-lo[1])*k; d.line([(0,y),(w,y)],fill=(236,236,236) if g%5 else (205,205,205)); d.text((1,y-11),str(int(g)),fill=(150,150,150))
    def line(s,col,wd):
        for q in s: d.line([P(q[0]),P(q[1])],fill=col,width=wd)
    for v,t in skin or []: line(cut(v,t,ax,c),(0,0,0),2)
    seen={}
    for p,v,t in common():
        if v[:,ax].min()>c or v[:,ax].max()<c: continue
        s=cut(v,t,ax,c)
        if len(s): line(s,COLS[p['s']],2); e=s.reshape(-1,3).mean(0); seen.setdefault(p['n'],(e,COLS[p['s']]))
    for n,v,t,col in own:
        if v[:,ax].min()>c or v[:,ax].max()<c: continue
        s=cut(v,t,ax,c); line(s,col,3)
    if labels:
        for n,(e,col) in seen.items(): x,y=P(e); d.text((x-len(n)*2.5,y-5),n[:26],fill=tuple(int(q*.7) for q in col))
    d.text((4,4),'xyz'[ax]+'=%.4f'%c,fill=(0,0,0)); return im
if __name__=='__main__':
    U=organ('uterus'); BL=organ('urinary-bladder'); own=[(n,v,t,(220,30,120)) for n,(v,t) in U.items() if 'wall' not in n]+[(n,v,t,(230,170,0)) for n,(v,t) in BL.items()]
    view(0,.0006,((-.10,.70),(.08,.90)),6800,own,skin=patch()).save('../q/sag.png')
