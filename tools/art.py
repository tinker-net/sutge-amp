"""Finishes the user's drawings (~/referencias-amplis/nuevos) for the page:
   clean outline, even cloth and the proportions of the real thing.
   Height is won or lost in cloth or tolex, never by stretching letters or knobs.
   python3 -I tools/art.py OUTDIR [names]      (needs numpy, scipy, Pillow)"""
import sys,os,numpy as np
from multiprocessing import get_context
from PIL import Image
from scipy.ndimage import gaussian_filter as G,gaussian_filter1d as G1,median_filter,binary_fill_holes,binary_opening,label,distance_transform_edt as D
SRC=os.path.expanduser('~/referencias-amplis/nuevos/')
# file, real front inches (w,h), y where the front begins, y where the case ends, cloth box, logo boxes, splice band, what to cut below
C=dict
A={
'fender-bassman-blonde':C(f='bassman.png',px=1092,clean=1,wh=(22.25,8.9),top=70,cloth=(41,199,1045,423),keep=[(105,226,335,397)],band=(397,421),flat=0,cut=1,feet=1),
'fender-deluxe-tweed-1957':C(f='amp_Fender_Deluxe',wh=(20,16.75),top=33,cloth=(34,103,754,589),cut=1,feet=1),
'fender-pano-verb':C(f='pano.jpeg',dark=0,px=1000,clean=1,wh=(26.6,25.6),top=58,cloth=(36,173,966,881),keep=[(62,188,270,344)],band=(350,870),plain=(1.085,1.02,.895)),
'fender-super-reverb-1965':C(f='super.jpeg',dark=14,px=1000,wh=(25.12,24.75),top=68,cloth=(39,179,957,979),keep=[(88,212,277,340)],band=(345,965),low=(.05,.14),plain=1),
'marshall-jtm50-1967':C(f='amp_Marshall_JTM50',wh=(26,9.6),top=33,band=(200,282),feet=1),
'marshall-super-bass-1968':C(f='amp_Marshall_Super_Bass',wh=(29.1,10.6),top=46,band=(240,300),feet=1),
'matchless-phoenix-35':C(f='amp_Matchless_Phoenix_35',wh=(21.5,9.3),top=61,feet=1),
'orange-gro-100':C(f='gro100.png',px=1115,clean=1,wh=(21.65,9.58),top=50),
'orange-rockerverb-100-mkii':C(f='amp_Orange_Rockerverb_100',wh=(21.65,9.9),top=19,feet=1),
'tone-king-imperial-mkii':C(f='amp_Tone_King_Imperial_MKII',wh=(22.5,9.3),top=44,feet=1),
'two-rock-crs':C(f='amp_Two_Rock_Classic_Reverb',wh=(20.65,10.7),top=69,cut=1,feet=1),
'vox-ac30':C(f='amp_Vox_AC30_Head',wh=(27.76,9.7),top=36,feet=1),
'cab/bassman':C(f='cab_Fender_Bassman_4x10',wh=(23.5,23),top=37,cloth=(32,96,758,725),band=(120,700),cut=1,soft=.5,feet=1),
'cab/super':C(f='cab_Fender_Super_Reverb',wh=(25.12,24.75),top=7,cloth=(28,29,802,760),keep=[(58,45,240,180)],band=(195,735),weave=1,feet=1),
'cab/deluxe':C(f='cab_Fender_Super_Reverb',wh=(24.5,17.5),top=7,cloth=(28,29,802,760),keep=[(58,45,240,180)],band=(195,735),weave=1,feet=1),
'cab/twin':C(f='twin2.jpeg',dark=0,px=1081,clean=1),
'cab/black-4':C(f='cab_Kerry_Wright_4x12',wh=(30,29.5),top=2,feet=1),
'cab/matchless':C(f='cab_Matchless_2x12',wh=(27,21),top=48,cloth=(34,249,791,630),band=(265,620),feet=1),
'cab/mesa-2':C(f='mesa.jpeg',dark=0,px=1098,wh=(30.125,17.5),top=40,feet=1),
'cab/marshall':C(f='Marshall 4x12.jpeg',white=1,px=960,clean=1,grey=1,wh=(30.3,29.7),top=3),
'cab/hiwatt':C(f='hiwatt 4x12.jpeg',white=1,square=1,px=960,clean=1,wh=(29.5,29.5),top=0),
'cab/mesa-4':C(f='mesa 4x12.jpeg',white=1,square=1,px=960,clean=1,grey=1,wh=(29.9,30.4),top=0),
'cab/imperial':C(f='imperial 1x12.jpeg',white=1,square=1,px=960,clean=1),
'cab/black-2':C(f='negra 2x12.jpeg',white=1,px=1000,clean=1,grey=1,floor=(1608,1632,(221,297),(1755,1831))),
'cab/orange':C(f='cab_Orange_PPC412',wh=(30.71,29.13),top=2,cloth=(77,75,846,772),keep=[(360,230,560,480)],band=(485,760),feet=1,base=(.04,.11)),
'cab/vox':C(f='cab_Vox_AC30_2x12',wh=(27.76,22.48),top=5,cloth=(36,199,838,584),flat=0,band=(212,575),free=(30,150),feet=1),
}
def outline(m,below=False,base=None,low=None):
    """The outline in parts, or shadows are left where they meet: the case with straight sides and round corners,
    the handle by itself and, when they stay (`below`), what the case stands on."""
    H,W=m.shape;m=m>.5;l,_=label(m);s=np.bincount(l.ravel());s[0]=0;m=l==s.argmax();full=binary_fill_holes(m);w=full.sum(1);ys=np.where(w>w.max()*.9)[0];y0,y1=ys[0],ys[-1];y,x=np.arange(H)[:,None],np.arange(W)[None,:]
    f=full[(y0+y1)//2];xl,xr=np.where(f)[0][[0,-1]];n=xr-xl
    def line(cols,edge,q):
        """A straight edge through most of what is measured, that passes over bumps."""
        c,v=cols,edge[cols].astype(float);k=np.ones(len(c),bool)
        for _ in range(6): p=np.polyfit(c[k],v[k],1);r=v-np.polyval(p,c);k=(r>-q[0])&(r<q[1])if ((r>-q[0])&(r<q[1])).sum()>len(c)*.2 else k
        return np.polyval(p,np.arange(len(edge)))
    top=full.argmax(0);bot=H-1-full[::-1].argmax(0);side=np.r_[np.arange(xl+int(n*.05),xl+int(n*.2)),np.arange(xl+int(n*.8),xl+int(n*.95))];T=line(side,top,(1.5,3));c=np.r_[np.arange(xl+int(n*base[0]),xl+int(n*base[1])),np.arange(xr-int(n*base[1]),xr-int(n*base[0]))] if base else np.arange(xl+int(n*.3),xl+int(n*.7));B=line(c,bot,(3,1.5))
    band=full&(y>=T)&(y<=B);k=band.any(1);a,b=np.where(k)[0][[0,-1]]
    def edge(v):
        r=v.astype(float);q=r[a:b+1].copy();c=max(8,len(q)//14);wide=min(151,(len(q)//3)|1);q[:c]=np.median(q[c:2*c]);q[-c:]=np.median(q[-2*c:-c]);r[a:b+1]=G1(median_filter(q,wide,mode='nearest'),14,mode='nearest');return r
    L=edge(band.argmax(1));R=edge(W-1-band[:,::-1].argmax(1));e=1.6;ss=lambda d:np.clip(d+.5,0,1);G2=lambda z,q:np.clip((G(z.astype(float),q)-.5)*q*2.2+.5,0,1)
    dl,dr,dt,db=x-L[:,None]-e,R[:,None]-x-e,y-T-e,B-y-e;case=ss(dl)*ss(dr)*ss(dt)*ss(db)*(y>=a)*(y<=b)
    # corners as round as they are drawn; those of a case seen from above, as they are
    z=int(n*.07)
    for h,v,sx,sy in ((dl,dt,x<xl+z,y<a+z),(dr,dt,x>xr-z,y<a+z),(dl,db,x<xl+z,y>b-z),(dr,db,x>xr-z,y>b-z)):
        q=sx&sy;gone=(q&(h>0)&(v>0)&~band).sum();rad=float(np.clip(np.sqrt(gone/.2146),4,1e9))
        if rad>z*.9: case=np.where(q,np.minimum(case,G2(band,3)),case);continue
        case=np.where((h<rad)&(v<rad)&(h>-2)&(v>-2)&q,np.minimum(case,ss(rad-np.hypot(rad-h,rad-v))),case)
    # the handle: what is tall enough above the case; not the shadow of a flat thing
    up=binary_opening(m&(y<T),np.ones((7,1)));l,c=label(up);keep=np.zeros_like(m)
    for j in range(1,c+1):
        yy,xx=np.where(l==j)
        if np.ptp(yy)>=9 and len(yy)>200: keep|=l==j
    keep|=(y>=T)&(y<T+3)&keep[np.clip(np.floor(T).astype(int)-2,0,H-1),np.arange(W)][None,:]
    out=np.maximum(case,G2(keep,1.6)*(y<T+3))
    if below:
        lo=binary_opening(full&(y>B-3),iterations=2)
        if low: u=(x-xl)/n;lo&=((u>low[0])&(u<low[1]))|((1-u>low[0])&(1-u<low[1]));out=np.maximum(out,G2(lo,1.6)*(y>B-3))
    return out
def even(a,box,keep):
    """The cloth without its stains: the broad light stays, the blotches go. The logo only follows the light."""
    x0,y0,x1,y1=box;c=a[y0:y1,x0:x1,:3];h,w=c.shape[:2];yy,xx=np.mgrid[:h,:w];d=np.minimum.reduce([xx,w-1-xx,yy,h-1-yy]);m=(d>=14).astype(float)
    for u0,v0,u1,v1 in keep: m[max(0,v0-y0):v1-y0,max(0,u0-x0):u1-x0]=0
    bl=lambda z,s:G(z*m,s,mode='constant')/np.maximum(G(m,s,mode='constant'),1e-4)
    # far from any cloth (under the logo) the narrow average fades into the broad one
    sure=np.clip(G(m,14,mode='constant')*3,0,1);lum=c.mean(2);low=bl(lum,14);sd=np.sqrt(np.maximum(bl(lum**2,14)-low**2,1e-5));k=1+(np.clip(bl(sd,160)/sd,.75,1.35)-1)*sure*np.clip(G(m,3)*2-1,0,1)
    out=np.empty_like(c)
    for i in range(3): lo=bl(c[...,i],14);hi=bl(c[...,i],160);out[...,i]=c[...,i]+(hi-lo)*sure+(c[...,i]-lo)*(k-1)
    t=np.clip((d-3)/14,0,1)[...,None];a=a.copy();a[y0:y1,x0:x1,:3]=c*(1-t)+np.clip(out,0,1)*t;return a
def splice(a,band,delta,free=None):
    """delta rows more (or less) inside the band, joined where the weave agrees, along the seam of least difference."""
    b0,b1=band;H=a.shape[0];o=12
    while abs(delta)>=3:
        room=b1-b0-2*o;step=int(np.clip(delta,-room*.75,room*.75));best=None;lum=a[...,:3].mean(2)*a[...,3]
        tol=4 if abs(delta)>10 else 2
        # rows[:q+o] and then rows[p-o:], where q-p is what is won
        for d in range(*free) if free else range(step-tol*3,step+tol*3+1) if abs(step)<abs(delta) or abs(delta)>30 else range(step-tol,step+tol+1):
            if d==0: continue
            for q in range(b0+o+max(d,0),b1-o+min(d,0)+1,2):
                p=q-d
                if p-o<b0 or p+o>b1: continue
                e=np.abs(lum[q-o:q+o]-lum[p-o:p+o]).mean()*(1+(.002 if free else .012)*abs(d-step))
                if best is None or e<best[0]: best=(e,q,p,d)
        if best is None: break
        _,q,p,d=best;U=a[q-o:q+o];V=a[p-o:p+o];E=((U-V)**2).sum(2);n=2*o;cost=E.copy()
        for x in range(1,E.shape[1]):
            c=cost[:,x-1];cost[:,x]+=np.minimum(c,np.minimum(np.r_[c[1:],1e9],np.r_[1e9,c[:-1]]))
        s=np.empty(E.shape[1],int);s[-1]=cost[4:n-4,-1].argmin()+4
        for x in range(E.shape[1]-2,-1,-1):
            lo=max(4,s[x+1]-1);hi=min(n-4,s[x+1]+2);s[x]=cost[lo:hi,x].argmin()+lo
        w=np.clip((np.arange(n)[:,None]-s[None,:])/3+.5,0,1)[...,None];a=np.concatenate([a[:q-o],U*(1-w)+V*w,a[p+o:]],0);b1+=d;delta-=d
        if free: break
    return a,delta
def cutout(im,dark):
    """The amplifier out of a picture on a dark background. The background is what joins the border, or the hole under
    the handle, without crossing the black line drawn around things (at most `dark`) or anything as light as the covering; 0: a pure black background."""
    from scipy.ndimage import binary_closing,binary_erosion,binary_dilation
    a=np.asarray(im.convert('RGB'),float);z=a.max(2)
    if dark:
        z=G(z,.7);light=z>dark;l,_=label(binary_erosion(light&(G(z,1)<34),iterations=3,border_value=1));ids=np.unique(np.r_[l[0],l[-1],l[:,0],l[:,-1]]);room=np.isin(l,ids[ids>0]);H,W=z.shape
        w=(~room).sum(1);top=np.where(w>w.max()*.8)[0][0];n=np.bincount(l.ravel());n[0]=0
        for k in np.where(n>2000)[0]:
            ys,xs=np.where(l==k)
            if k not in ids and ys.max()<top+4 and abs(np.median(z[ys,xs])-np.median(z[room]))<14: room|=l==k
        room=binary_dilation(room,iterations=3);inside=light&~room;inside=binary_closing(np.pad(inside,20),iterations=4)[20:-20,20:-20]
        m=~room&binary_dilation(inside,iterations=4);m=binary_opening(m,iterations=2)
    else: m=G(z,1.2)>12
    m=binary_closing(np.pad(m,20),iterations=6)[20:-20,20:-20] if not dark else m
    l,_=label(m);n=np.bincount(l.ravel());n[0]=0;m=l==n.argmax();full=binary_fill_holes(m);w=full.sum(1);top=np.where(w>w.max()*.8)[0][0];l,k=label(full&~m)
    for j in range(1,k+1):
        ys=np.where(l==j)[0]
        if len(ys)>2000 and ys.mean()<top: full[l==j]=False
    al=np.clip((G(full.astype(float),3)-.5)*4+.5,0,1);return Image.fromarray(np.dstack([a,al*255]).round().astype('uint8'),'RGBA')
def upright(im):
    """A case drawn a little crooked or in perspective, squared by its own four sides."""
    a=np.asarray(im.convert('RGB'),float).min(2);l,_=label(G(a,.8)>150);ids=np.unique(np.r_[l[0],l[-1],l[:,0],l[:,-1]]);m=~np.isin(l,ids[ids>0]);l,_=label(m);n=np.bincount(l.ravel());n[0]=0;m=binary_fill_holes(l==n.argmax())
    H,W=m.shape;w=m.sum(1);ys=np.where(w>w.max()*.9)[0];y0,y1=ys[0],ys[-1];xs=np.where(m[(y0+y1)//2])[0];x0,x1=xs[0],xs[-1]
    y=np.arange(int(y0+(y1-y0)*.15),int(y0+(y1-y0)*.85));x=np.arange(int(x0+(x1-x0)*.32),int(x0+(x1-x0)*.68));t=np.r_[np.arange(int(x0+(x1-x0)*.08),int(x0+(x1-x0)*.16)),np.arange(int(x0+(x1-x0)*.84),int(x0+(x1-x0)*.92))]
    fit=lambda u,v:np.polyfit(u,v,1);L=fit(y,m[y].argmax(1));R=fit(y,W-1-m[y][:,::-1].argmax(1));T=fit(t,m[:,t].argmax(0));B=fit(x,H-1-m[::-1][:,x].argmax(0))
    def meet(h,v): yy=(h[0]*v[1]+h[1])/(1-h[0]*v[0]);return v[0]*yy+v[1],yy
    q=[meet(T,L),meet(T,R),meet(B,R),meet(B,L)];l,r=(q[0][0]+q[3][0])/2,(q[1][0]+q[2][0])/2;t,b=(q[0][1]+q[1][1])/2,(q[2][1]+q[3][1])/2
    M=[];V=[]
    for (u,v),(X,Y) in zip(q,((l,t),(r,t),(r,b),(l,b))): M+=[[X,Y,1,0,0,0,-u*X,-u*Y],[0,0,0,X,Y,1,-v*X,-v*Y]];V+=[u,v]
    return im.convert('RGB').transform(im.size,Image.PERSPECTIVE,np.linalg.solve(np.array(M),np.array(V)),Image.BICUBIC,fillcolor=(255,255,255)),(l,r,b)
def lift_off(im,floor=None,sides=None):
    """The cabinet out of a picture on white, up to the thin dark line that is drawn around it and that has to stay."""
    from scipy.ndimage import binary_closing
    a=np.asarray(im.convert('RGB'),float);l,_=label(G(a.min(2),.6)>150);ids=np.unique(np.r_[l[0],l[-1],l[:,0],l[:,-1]]);m=~np.isin(l,ids[ids>0])
    if floor: # it stands on a drawn shadow: the case ends here, and below there are only its own feet
        y0,y1,*feet=floor;m[y0:]=False;yy,xx=np.mgrid[:m.shape[0],:m.shape[1]]
        for u0,u1 in feet: c=9;m|=(yy>=y0-4)&(yy<y1)&(xx>=u0)&(xx<u1)&(np.hypot(np.maximum(np.maximum(u0+c-xx,xx-u1+c),0),np.maximum(yy-y1+c,0))<=c)
    l,_=label(binary_opening(m,iterations=2));n=np.bincount(l.ravel());n[0]=0;m=l==n.argmax()
    w=m.sum(1);ys=np.where(w>w.max()*.9)[0];q=binary_closing(np.pad(m,30),np.ones((1,25)))[30:-30,30:-30];m[ys[0]-8:ys[-1]+8]=q[ys[0]-8:ys[-1]+8] # white piping that reaches the edge
    if floor: m[:ys[0]+3]=False
    seen=m.copy()
    if sides: # a straight edge below, but for the feet
        x0,x1,b=sides;b=int(round(b))-1;x=np.arange(int(x0+(x1-x0)*.05),int(x1-(x1-x0)*.05));foot=m[b+7,x];foot=np.convolve(foot,np.ones(9),'same')>0;x=x[~foot];m[b+1:b+7,x]=False;m[b-8:b+1,x]=True
    full=binary_fill_holes(m);w=full.sum(1);top=np.where(w>w.max()*.8)[0][0]
    # the white seen under the handle
    l,k=label(full&(G(a.min(2),.8)>200)&(np.arange(len(w))[:,None]<top))
    for j in range(1,k+1):
        if (l==j).sum()>1500: full[binary_opening(np.pad(l==j,2),iterations=1)[2:-2,2:-2]]=False
    # the outline has mixed with the white: its colour comes from a step further in
    d=D(full);i=D(~((d>2.6)&(D(binary_fill_holes(seen))>3.2)),return_distances=False,return_indices=True);a=a[i[0],i[1]];al=np.clip((G((d>1.2).astype(float),1.6)-.5)*2.4+.5,0,1);return Image.fromarray(np.dstack([a,al*255]).round().astype('uint8'),'RGBA')
def plain(a,box,keep,hue=(1.01,1.0,.985)):
    """One colour of thread: the green and purple blotches of the drawing go, its light and its weave stay."""
    x0,y0,x1,y1=box;c=a[y0:y1,x0:x1,:3];l=c.mean(2,keepdims=True);m=np.ones(c.shape[:2],bool)
    for u0,v0,u1,v1 in keep: m[max(0,v0-y0):v1-y0,max(0,u0-x0):u1-x0]=False
    hue=np.array(hue)/np.mean(hue);w=G(m.astype(float),3)[...,None];a=a.copy();a[y0:y1,x0:x1,:3]=np.clip(c*(1-w)+l*hue*w,0,1);return a
def weave(a,box):
    """The cloth of the new drawing of the Super Reverb, badge and all, on a cabinet drawn with little more than stripes."""
    r=A['fender-super-reverb-1965'];im=cutout(Image.open(SRC+r['f']).convert('RGBA'),r['dark'])
    im=im.crop(im.getchannel('A').point(lambda v:255*(v>127)).getbbox()).convert('RGBa');im=im.resize((r['px'],round(im.height*r['px']/im.width)),Image.LANCZOS).convert('RGBA')
    b=np.asarray(im,float)/255;b=plain(even(b,r['cloth'],r['keep']),r['cloth'],r['keep']);u0,v0,u1,v1=r['cloth'];u0+=7;u1-=7;v0+=7;v1-=9
    x0,y0,x1,y1=box;f=(x1-x0)/(u1-u0);c=b[v0:v1,u0:u1].copy();c[...,3]=1;need=int(round((y1-y0)/f))-c.shape[0]
    c,_=splice(c,(r['band'][0]-v0,r['band'][1]-v0-8),need);h,w=y1-y0,x1-x0
    c=np.dstack([np.asarray(Image.fromarray(c[...,i].astype('float32')).resize((w,h),Image.LANCZOS)) for i in range(3)])
    # it goes in under the frame: a soft edge and a little shade
    yy,xx=np.mgrid[:h,:w];d=np.minimum.reduce([xx,w-1-xx,yy,h-1-yy]).astype(float);t=np.clip((d-2)/3,0,1)[...,None];c=c*(1-.45*np.exp(-d/5))[...,None]
    a=a.copy();a[y0:y1,x0:x1,:3]=a[y0:y1,x0:x1,:3]*(1-t)+np.clip(c,0,1)*t;return a
def foot():
    """A rubber foot, from the drawing of the Imperial, with what it takes of the width (inches 22.5)."""
    a=np.asarray(Image.open(SRC+A['tone-king-imperial-mkii']['f']+'.webp').convert('RGBA'),float)/255;m=a[...,3]>.5;n=m.sum(1);y=np.where(n>n.max()*.9)[0][-1]+3;b=np.where(m[:,:].any(1))[0][-1]
    cols=np.where(m[y+4,:a.shape[1]//2])[0];x0,x1=cols[0]-3,cols[-1]+4;q=a[y:b+2,x0:x1].copy();
    # a clean rounded edge; the dark of the rubber reaches it
    al=G((np.pad(q[...,3],((12,12),(12,12)),mode='edge')>.5).astype(float),2.5)[12:-12,12:-12];al=np.clip((al-.56)/.2+.5,0,1);i=D(~(al>.95),return_distances=False,return_indices=True);q[...,:3]=q[i[0],i[1],:3];q[...,3]=al;return q,a.shape[1]/22.5
def stand(a,inches):
    """Feet for a case drawn without them."""
    q,ppi=foot();s=a.shape[1]/inches/ppi;w,h=round(q.shape[1]*s),max(4,round(q.shape[0]*s*1.25))
    pm=np.dstack([q[...,:3]*q[...,3:],q[...,3]]).astype('float32');q=np.dstack([np.asarray(Image.fromarray(pm[...,j]).resize((w,h),Image.LANCZOS)) for j in range(4)]).clip(0,1)
    H,W=a.shape[:2];up=3;out=np.zeros((H+h-up,W,4));x=round(W*.075)
    out[H-up:,x:x+w]=q;out[H-up:,W-x-w:W-x]=q[:,::-1]
    al=a[...,3:];top=out[:H];mix=al+top[...,3:]*(1-al);rgb=a[...,:3]*al+top[...,:3]*(1-al);out[:H]=np.dstack([rgb,mix]);t=np.maximum(out[...,3:],.004);out[...,:3]=np.clip(out[...,:3]/t,0,1);return out
def make(k,out):
    r=A[k];im=Image.open(SRC+r['f']+('' if '.' in r['f'] else '.webp')).convert('RGBA')
    if 'dark' in r: im=cutout(im,r['dark'])
    if r.get('white'): im,sides=upright(im) if r.get('square') else (im,None);im=lift_off(im,r.get('floor'),sides)
    if r.get('px'): # a large picture with room around it: to the case, at the size of the others
        im=im.crop(im.getchannel('A').point(lambda v:255*(v>127)).getbbox());im=im.convert('RGBa').resize((r['px'],round(im.height*r['px']/im.width)),Image.LANCZOS).convert('RGBA')
    a=np.asarray(im,float)/255;H0=a.shape[0]
    m=a[...,3]>.5;wide=m.sum(1);rows=np.where(wide>wide.max()*.93)[0];end=rows[-1]
    if r.get('cut'): a=a[:end-1]
    if r.get('weave'): a=weave(a,r['cloth'])
    elif r.get('cloth') and r.get('flat',1): a=even(a,r['cloth'],r.get('keep',[]))
    if r.get('plain'): a=plain(a,r['cloth'],r.get('keep',[]),*([r['plain']] if r['plain']!=1 else []))
    if r.get('soft'): # thin light lines on dark: a little softer, or they ripple when the page shows them small
        x0,y0,x1,y1=r['cloth'];q=a[y0:y1,x0:x1,:3];a[y0:y1,x0:x1,:3]=G(q,(r['soft'],r['soft'],0))
    if r.get('grey'): # black covering drawn with a green or blue cast
        g=a[...,:3].mean(2,keepdims=True);w=np.clip((np.maximum(a[...,1],a[...,2])-a[...,0])*70,0,1)[...,None];a[...,:3]=a[...,:3]*(1-w)+g*w
    if r.get('black'):
        x0,y0,x1,y1=r['cloth'];t=np.ones(a.shape[:2]);t[y0:y1,x0:x1]=0;s=a[...,2]-a[...,0];g=a[...,:3].mean(2,keepdims=True);w=(np.clip(s*60,0,1)*t)[...,None];a[...,:3]=a[...,:3]*(1-w)+g*.92*w
    # colour under the outline comes from inside, so that no old background shows
    al=a[...,3]
    if not r.get('clean'): core=D(a[...,3]>.6)>3.2;i=D(~core,return_distances=False,return_indices=True);edge=~core;al=outline(a[...,3],not r.get('feet'),r.get('base'),r.get('low'));near=(D(a[...,3]>.6)<=1.6);a[...,:3][near]=a[i[0],i[1],:3][near];a[...,3]=al
    solid=al>.5;c=solid.sum(0);xs=np.where(c>c.max()*.8)[0];w=xs[-1]-xs[0]+1;have=end-r.get('top',0);want=w*r['wh'][1]/r['wh'][0] if 'wh' in r else have;note='';left=want-have
    if r.get('band') and abs(left)>8:
        a,left=splice(a,r['band'],int(round(left)),r.get('free'))
        if not r.get('clean'): a[...,3]=outline(a[...,3],not r.get('feet'),r.get('base'),r.get('low'))
        note+=f' pieza {want-have:+.0f}'
    f=1+(left/ (want-left) if want-left else 0)
    f=float(np.clip(f,.94,1.06));ys,xs=np.where(a[...,3]>.04);a=a[ys.min():ys.max()+1,xs.min():xs.max()+1]
    if abs(f-1)>.004:
        pm=np.dstack([a[...,:3]*a[...,3:],a[...,3]]).astype('float32');h=round(a.shape[0]*f);q=np.dstack([np.asarray(Image.fromarray(pm[...,j]).resize((a.shape[1],h),Image.LANCZOS)) for j in range(4)]);al=np.clip(q[...,3],0,1);a=np.dstack([np.clip(q[...,:3]/np.maximum(al,.02)[...,None],0,1),al]);note+=f' escala {f:.3f}'
    if r.get('feet'): a=stand(a,r['wh'][0])
    s=np.clip(a,0,1);img=Image.fromarray((s*255).round().astype('uint8'),'RGBA')
    # how much of the picture is handle above the case, for what stands on it
    t=(s[...,3]>.5).sum(1);lift=int(np.where(t>t.max()*.6)[0][0]);p=os.path.join(out,k+'.webp');os.makedirs(os.path.dirname(p),exist_ok=True);img.save(p,quality=90,method=5)
    return f"{k:30s} {img.width}x{img.height} ratio {img.width/img.height:.3f} lift {lift/img.height:.3f} caja {w} de {img.width}{note} pide {want/have:.3f}"
if __name__=='__main__':
    out=sys.argv[1]
    with get_context('fork').Pool(3) as p: print(*p.starmap(make,[(k,out) for k in (sys.argv[2:] or A)]),sep='\n')
