import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from bview import *; import sect
sect._c['c']=chest(lo=1.0,hi=1.36); sect.COLS['fascia']=(80,170,190)
ims=[view(1,y,((-.02,-.17),(.24,.16)),1900,labels=False,skin=[(X,T),(X*mx,T)]) for y in (1.10,1.14,1.17,1.20,1.23,1.26)]
W=sum(i.width for i in ims[:3]); im=Image.new('RGB',(W,ims[0].height*2),'white')
for k,i in enumerate(ims): im.paste(i,((k%3)*i.width,(k//3)*i.height))
im.save('../q/chest_cut.png'); print(im.size)
