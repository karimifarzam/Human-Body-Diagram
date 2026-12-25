import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from draw import raster
from PIL import Image
def sheet(out,sets,views=('front','left','back'),h=800):
    o=[raster(s,x,h) for s in sets for x in views]; W=sum(i.width for i in o); im=Image.new('RGB',(W,max(i.height for i in o)),'white'); x=0
    for i in o: im.paste(i,(x,0)); x+=i.width
    im.save(out); print(im.size)
