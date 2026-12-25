import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from sect import *; import sect
from fit import our_skin
V,T,N=our_skin(); X=np.load('/home/user/anat/male/skin_f.npy')
def chest(sys_=('bone','muscle','fascia'),lo=1.0,hi=1.34):
    o=[]
    for p in m.parts:
        if p['s'] not in sys_ or not p['v'][1]: continue
        v=m.v(p)
        if v[:,1].min()>1.46 or v[:,1].max()<1.05: continue
        v=IN(v)
        if v[:,1].min()>hi or v[:,1].max()<lo or v[:,0].min()>.24: continue
        o.append((p,v,m.t(p)))
        if p['x']: o.append((p,v*mx,m.t(p)))
    return o
if __name__=='__main__':
    n=N if isinstance(N,np.ndarray) else np.array(N); R=[p for p in m.of('skin')]; print(sorted({p['n'] for p in R if 'ipple' in p['n'] or 'reola' in p['n'] or 'amm' in p['n']}))
    sel=np.isin(n,['Mammary region']); q=X[sel]; k=q[:,2].argmax(); print('most forward',q[k].round(4),'region',q.min(0).round(3),q.max(0).round(3))
    sect._c['c']=chest(); sect.COLS['fascia']=(80,170,190); tip=q[k]
    ims=[view(0,x,((-.03,1.02),(.16,1.30)),2600,labels=x==tip[0],skin=[(X,T),(X*mx,T)]) for x in (tip[0]-.03,tip[0],tip[0]+.03)]+[view(1,y,((-.02,-.05),(.20,.16)),2600,labels=False,skin=[(X,T),(X*mx,T)]) for y in (tip[1]+.04,tip[1],tip[1]-.035)]
    W=sum(i.width for i in ims[:3]); im=Image.new('RGB',(max(W,sum(i.width for i in ims[3:])),ims[0].height+ims[3].height),'white'); x=0
    for i in ims[:3]: im.paste(i,(x,0)); x+=i.width
    x=0
    for i in ims[3:]: im.paste(i,(x,ims[0].height)); x+=i.width
    im.save('../q/breast_cut.png'); print(im.size)
