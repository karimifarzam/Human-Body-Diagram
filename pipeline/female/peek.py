import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from draw import *; from look import parts; H='/home/user/anat/hra/3d-vh-f-'
a=[]; k=0
for f in ('uterus','fallopian-tube-l','fallopian-tube-r','ovary-l','ovary-r'):
    for n,up,v,t in parts(H+f+'.glb'):
        if 'wall' in n: continue
        a.append((v,t,COL[k%len(COL)])); k+=1
b=[(v,t,COL[i]) for i,(n,up,v,t) in enumerate(parts(H+'urinary-bladder.glb'))]
g=parts(H+'mammary-gland-l.glb'); c=[(v,t,COL[i]) for i,(n,up,v,t) in enumerate(g) if 'lobes' in n or 'duct' in n or 'sinus' in n]; d=[(v,t,COL[i]) for i,(n,up,v,t) in enumerate(g) if 'suspens' in n or 'nipple' in n]; e=[(v,t,COL[i]) for i,(n,up,v,t) in enumerate(g) if 'fat' in n]
ims=[raster(a,'front',560),raster(a,'left',380),raster(b,'left',380),raster(c,'front',560),raster(c,'left',560),raster(d,'front',420),raster(e,'front',420),raster(e,'left',420)]
W=sum(i.width for i in ims); o=Image.new('RGB',(W,max(i.height for i in ims)),'white'); x=0
for i in ims: o.paste(i,(x,0)); x+=i.width
o.save('../q/peek.png'); print(o.size)
