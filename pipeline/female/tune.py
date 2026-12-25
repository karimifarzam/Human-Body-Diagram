import sys; sys.path.insert(0,'/tmp/claude-0/s/446554240145/scratchpad/fem')
from woman import *
from scipy.optimize import least_squares
cache={}
def tg(n):
    if n not in cache: cache[n]=mh.target(n)*.1
    return cache[n]
BASE={w:mh.body('female',weight=w) for w in (.5,.75,1.)}
SL={'waist':'torso/measure-waist-circ','under':'torso/measure-underbust-circ','bust':'torso/measure-bust-circ','hips':'torso/measure-hips-circ','thigh':'legs/measure-thigh-circ','knee':'legs/measure-knee-circ','calf':'legs/measure-calf-circ','ankle':'feet/measure-ankle-circ' if False else 'legs/l-lowerleg-fat'}
NM=['waist','under','bust','hips','thigh','knee','calf']
def shape(x):
    w=float(np.clip(x[0],.5,1)); a,b=(.5,.75) if w<.75 else (.75,1.); f=(w-a)/.25; v=BASE[a]*(1-f)+BASE[b]*f
    for n,s in zip(NM,x[1:]): v=v+abs(s)*tg(SL[n]+('-incr' if s>0 else '-decr'))
    return v
def girths(v):
    P=v[:BODY]; h=np.ptp(P[:,1]); lo=P[:,1].min(); nip=v[8451][1]-lo; na=part_w([n for n in ORD if n.startswith(('upperarm','lowerarm','wrist','finger','metacarpal','shoulder'))]); tt=TR[(na[TR]<.35).all(1)]
    f=lambda y:MM.trunk(P,tt,lo+y); L=lambda q:MM.limb(P,TR,lo+q*h,.02,.3)[0]*100
    ch=f(nip); un=f(nip-.055); wa=min(f(y)[0] for y in np.arange(.60,.68,.01)*h); wo=f(.60*h); hi=max(f(y)[0] for y in np.arange(.46,.54,.01)*h); hb=max(f(y)[1] for y in np.arange(.46,.54,.01)*h)
    return dict(chest=ch[0]*100,under=un[0]*100,waist=wa*100,omph=wo[0]*100,hip=hi*100,hipb=hb*100,thigh=max(L(.44),L(.42)),low=L(.30),knee=L(.27),calf=max(L(q) for q in (.19,.20,.21,.22,.23)),ankle=min(L(q) for q in (.05,.06,.07)),vol=MM.volume(P,TR)*1000)
WANT=dict(chest=88,under=75,waist=71.5,omph=76.5,hip=95.9,thigh=55.5,low=38.2,knee=35.5,calf=36.1,ankle=20.9)
if __name__=='__main__':
    V,T,N=our_skin(); mx=np.array([-1,1,1.]); 
    print('man',{k:round(float(x),1) for k,x in girths(np.concatenate([R['M'],mh.V0[BODY:]])).items()})
    def res(x):
        v,_,_=woman(shape(x)); g=girths(v); return [ (g[k]/WANT[k]-1)*30*(1 if k!='under' else .5) for k in WANT]+list(np.array(x[1:])*.06)+[(x[0]-.75)*.3]
    s=least_squares(res,[.75]+[0.]*len(NM),diff_step=.05,max_nfev=12); x=s.x; print('sliders',dict(zip(['weight']+NM,x.round(2)))); v,J,k=woman(shape(x)); g=girths(v); print('woman',{k:round(float(y),1) for k,y in g.items()}, 'bmi',round(g['vol']*.985/H/H,1))
    pickle.dump(dict(x=x,v=v,J=J,k=k),open('/home/user/anat/male/mhf.pkl','wb'))
    from show import sheet; c=(224,190,165)
    sheet('../q/woman.png',[[(R['M'],TR,c)],[(v[:BODY],TR,c)]],h=900)
