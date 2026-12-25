import numpy as np, gzip, json, zlib
J=json.load(open('/home/user/anat/woman/woman.json')); n=J['grid']['n']; q=np.fromfile('/home/user/anat/woman/field.i32','<i4').reshape(2,*n,3); lo,hi=np.array(J['grid']['lo']),np.array(J['grid']['hi'])
P=np.stack(np.meshgrid(*[np.linspace(lo[k],hi[k],n[k]) for k in range(3)],indexing='ij'),-1)
for f,name in enumerate(('inner','outer')):
    D=q[f]*1e-5; print(name,'largest',abs(D).max(),'per axis',abs(D).reshape(-1,3).max(0))
A=np.c_[P.reshape(-1,3),np.ones(P[...,0].size)]
for diag in (True,False):
    for f in (0,1):
        D=q[f]*1e-5; R=np.empty_like(D)
        for k in range(3):
            a=A if not diag else A[:,[k,3]]; 
            if k==0: a=a[:,:1] if diag else A[:,:1]
            c=np.linalg.lstsq(a,D[...,k].ravel(),rcond=None)[0]; R[...,k]=D[...,k]-(a@c).reshape(D.shape[:3]); 
            if diag: print(' axis',k,c.round(4))
        print('diag' if diag else 'full',f,'residual max per axis',abs(R).reshape(-1,3).max(0).round(4),'99%',np.quantile(abs(R).reshape(-1,3),.99,axis=0).round(4))
def lorenzo(a):
    for ax in range(3): a=np.diff(a,axis=ax,prepend=0)
    return a
def size(q,step):
    r=np.round(q*1e-5/step).astype(int); d=lorenzo(np.moveaxis(r,-1,0).reshape(-1,*n)[:, ...]) if 0 else np.stack([lorenzo(r[...,k]) for k in range(3)]); z=np.where(d<0,-2*d-1,2*d).astype('<u2'); b=z.view('u1').reshape(-1,2); s=b[:,0].tobytes()+b[:,1].tobytes(); return len(gzip.compress(s,9,mtime=0)),abs(d).max(),(d!=0).mean()
for step in (1e-5,2e-5,3e-5):
    print('step',step,'inner',size(q[0],step),'outer',size(q[1],step),'outer minus inner',size(q[1]-q[0],step))
