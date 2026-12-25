# Pictures of the pelvic parts with bones around them
import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from draw import raster; from adnexa import *; import pickle; from PIL import Image
COL={'Uterus':(205,140,125),'Ovary':(228,208,188),'Vagina':(200,125,120),'Urinary bladder':(222,184,150),'Female urethra':(210,170,140),'Uterine tube':(214,142,132),'Clitoris':(196,120,124),'Bulb of vestibule':(180,96,104),'Greater vestibular gland':(224,190,150),'Broad ligament of uterus':(226,178,160),'Sigmoid colon':(214,160,130),'Ureter':(230,200,140)}
MAT={LIG:(236,226,208),ARTERY:(196,40,36),VEIN:(70,86,150),NERVE:(236,206,90),22:(120,178,120),21:(120,178,120),LYMPH:(90,150,90),GUT:(214,160,130),FASCIA:(226,178,160),GLAND:(224,190,150),ORGAN:(210,140,130)}
def tubes(l,k=8): v,t,_=sweep(l[:,:3],l[:,3],l[:,3],k=k,frame=carried,w0=(.3,.2,1)); return v,t
def meshes(PARTS,hide=()):
    r=[]
    for p in PARTS:
        if p['n'] in hide: continue
        c=COL.get(p['n'],MAT.get(p['mat'],(200,200,200)))
        if len(p['v']): q=[(p['v'],p['t'])]
        else: q=[tubes(l) for l in p['l']]
        for v,t in q:
            r.append((v,t,c))
            if p['x']: r.append((v*mx,t[:,::-1],c))
    return r
def around(names,systems=('bone',),col=(222,214,196)):
    r=[]
    for p in m.parts:
        if p['s'] in systems and p['v'][1] and (names is None or p['n'] in names): v=IN(m.v(p)); r.append((v,m.t(p),col)); r+= [(v*mx,m.t(p)[:,::-1],col)] if p['x'] else []
    return r
if __name__=='__main__':
    P,own=pickle.load(open('/home/user/anat/male/pelvic.pkl','rb')); mode=sys.argv[1] if len(sys.argv)>1 else 'all'
    hide={'Sigmoid colon','Free taenia','Mesocolic taenia','Omental taenia'} if mode=='broad' else {'Broad ligament of uterus','Sigmoid colon','Free taenia','Mesocolic taenia','Omental taenia'} if mode!='all' else set()
    M=meshes(P,hide); B=around({'Hip bone','Sacrum','Coccyx'}) if mode=='bones' else []
    ims=[raster(M+B,w,900,box=b) for w,b in (('front',((-.075,.725),(.075,.905))),('back',((-.075,.725),(.075,.905))),('left',((-.095,.725),(.055,.905))))]+([raster(M+B,'top',900,box=((-.075,-.095),(.075,.055)))] if mode=='broad' else [])
    W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); x=0
    for i in ims: im.paste(i,(x,0)); x+=i.width
    im.save('../q/adnexa_%s.png'%mode); print(im.size)
