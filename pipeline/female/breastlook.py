import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from look import parts; from draw import raster; from PIL import Image; import numpy as np
P={n[5:-2]:(v,t) for n,up,v,t in parts('/home/user/anat/hra/3d-vh-f-mammary-gland-l.glb')}
C={'fat':(238,214,150),'mammary_lobes':(222,150,140),'main_lactiferous_ducts':(120,150,210),'main_lactiferous_sinuses':(90,110,190),'suspensory_ligaments':(235,235,225),'areola':(180,110,90),'nipple':(160,90,80),'areolar_tubercles':(150,90,80)}
ims=[]
for sel in (('mammary_lobes','main_lactiferous_ducts','main_lactiferous_sinuses','nipple'),('suspensory_ligaments','main_lactiferous_ducts'),('fat','areola','nipple')):
    for w in ('front','left'): ims.append(raster([(P[s][0],P[s][1],C[s]) for s in sel],w,430,box=((.02,.34),(.15,.48)) if w=='front' else ((-.03,.34),(.10,.48))))
W=sum(i.width for i in ims); im=Image.new('RGB',(W,max(i.height for i in ims)),'white'); x=0
for i in ims: im.paste(i,(x,0)); x+=i.width
im.save('../q/breast_hra.png'); print(im.size)
