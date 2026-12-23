#!/usr/bin/env python3
"""Drawings of the amplifiers: all to one scale (64 pixels an inch of the real thing), one light, one set of parts.
   cp assets/inter.woff2 tools/amps/; a Lato Bold goes there too, as LB.ttf
   python3 tools/amps/amps.py tex      cloths, and one page for each amplifier, here
   node --experimental-websocket tools/amps/shoot.js j.json      photographs them with Chromium (see run.sh there)
Then each PNG goes to assets/artwork as WebP, with the name in its .key file."""
import sys,json,base64,math
import numpy as np
from pathlib import Path
from PIL import Image
from scipy.ndimage import gaussian_filter as blur
from scipy.spatial import cKDTree
S=Path(__file__).resolve().parent.parent;P=S/'amps'/'parts';U=64
def tex(name,w,h,base,cell=8,deep=.5,shine=.35,seed=3):
    "Leather cloth: pebbles between creases, lit from above."
    r=np.random.default_rng(seed);n=int(w*h/cell**2);p=r.random((n,2))*[h,w];y,x=np.mgrid[:h,:w]
    wob=lambda s,k:blur(r.standard_normal((h,w)),s)*s*k
    q=np.stack([y+wob(5,5),(x+wob(5,5))*.86],-1);p[:,1]*=.86;d,_=cKDTree(p).query(q,k=2,workers=3);z=np.clip((d[...,1]-d[...,0])/cell*1.6,0,1)
    z=blur(z**.6+.25*blur(r.standard_normal((h,w)),1),.8);gy,gx=np.gradient(z);l=-(gy*.9+gx*.3)
    c=np.array(base)*(1-deep*.45*(1-z))[...,None]*(1+l*1.1*deep)[...,None]+shine*np.clip(l,0,1)[...,None]**1.5*np.array([1,.99,.96])
    Image.fromarray((np.clip(c,0,1)*255).astype('uint8')).save(S/'amps'/f'{name}.png')
def tweed(name,w,h):
    r=np.random.default_rng(2);y,x=np.mgrid[:h,:w]+0.;j=blur(r.standard_normal((h,w)),9)*9;t=(x+y*1.0+j*.8)/8.5
    row=np.floor(t);f=t-row;prof=np.clip(1-((f-.42)/.42)**2,0,1);tone=1+.05*r.standard_normal(int(t.max()+80))[row.astype(int)+40]
    beads=.88+.12*np.cos((x-y)*2*np.pi/6.3+row*2.1);c=np.array([1.0,.75,.34])*((.62+.50*prof)*tone*beads)[...,None]*(1+.10*blur(r.standard_normal((h,w)),50)*50)[...,None]
    Image.fromarray((np.clip(c,0,1)*255).astype('uint8')).save(S/'amps'/f'{name}.png')
def cloth(name,f,w,h):
    Image.fromarray((np.clip(f(w,h,np.random.default_rng(5)),0,1)*255).astype('uint8')).save(S/'amps'/f'{name}.png')
sys.path.insert(0,str(S));import cabs
# ---- piezas ----
im=lambda n,x,y,w,h,extra='':f'<image href="{n}" x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" preserveAspectRatio="none" {extra}/>'
size=lambda n:Image.open(P/f'{n}.png').size
def part(n,cx,cy,w,extra='',sh=True):
    a,b=size(n);h=w*b/a;return f'<g {"filter=url(#drop)" if sh else ""}>'+im(f'parts/{n}.png',cx-w/2,cy-h/2,w,h,extra)+'</g>'
def ink(n,x,y,w,col,sh=''):
    "A script in one colour; x,y is its upper left corner."
    a,b=size(n);h=w*b/a;return f'<foreignObject x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" {sh}><div xmlns="http://www.w3.org/1999/xhtml" style="width:100%;height:100%;background:{col};-webkit-mask:url(parts/{n}.png) 0 0/100% 100%"></div></foreignObject>'
def T(s,x,y,z,col='#f2f0ea',w=700,a='middle',sp=.02,f='Inter',extra=''): return f'<text x="{x:.1f}" y="{y:.1f}" font-size="{z:.1f}" font-family="{f}" font-weight="{w}" fill="{col}" text-anchor="{a}" letter-spacing="{z*sp:.2f}" {extra}>{s}</text>'
def R(x,y,w,h,r=0,fill='none',st='',sw=0,extra=''): return f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{r}" fill="{fill}" stroke="{st or "none"}" stroke-width="{sw}" {extra}/>'
L=lambda x1,y1,x2,y2,c,w:f'<path d="M{x1:.1f} {y1:.1f}L{x2:.1f} {y2:.1f}" stroke="{c}" stroke-width="{w}" fill="none"/>'
def screw(x,y,r=9): return f'<g filter="url(#drop)"><circle cx="{x}" cy="{y}" r="{r}" fill="url(#steel)"/><path d="M{x-r*.55} {y}h{r*1.1}M{x} {y-r*.55}v{r*1.1}" stroke="#222" stroke-width="{r*.24}"/></g>'
def scale_no(x,y,r,z,col,nums=('1','2','3','4','5','6','7','8','9','10'),a0=-150,a1=150):
    o='';n=len(nums)
    for i,s in enumerate(nums):
        a=math.radians(a0+(a1-a0)*i/(n-1));o+=T(s,x+r*math.sin(a),y-r*math.cos(a)+z*.36,z,col,700,sp=0)
    return o
def fluted(x,y,r,n,c1,c2): 
    d=''.join(f'{"M" if i==0 else "L"}{x+(r if i%2 else r*.94)*math.cos(i*math.pi/n):.2f} {y+(r if i%2 else r*.94)*math.sin(i*math.pi/n):.2f}' for i in range(2*n));return f'<path d="{d}Z" fill="{c1}" stroke="{c2}" stroke-width="1"/>'
def kfender(x,y,r,ang=-30):
    "Black skirt with its numbers, and the ribbed cap."
    a=math.radians(ang);return f'<g filter="url(#drop)"><circle cx="{x}" cy="{y}" r="{r}" fill="url(#skirt)"/><circle cx="{x}" cy="{y}" r="{r-.8}" fill="none" stroke="#fff" stroke-opacity=".22" stroke-width="1.2"/></g>'+scale_no(x,y,r*.79,r*.30,'#f3f1ec',a0=-150+ang,a1=150+ang)+f'<g filter="url(#drop)">{fluted(x,y,r*.56,20,"url(#cap)","#000")}</g><circle cx="{x}" cy="{y}" r="{r*.44}" fill="url(#captop)"/><ellipse cx="{x-r*.12}" cy="{y-r*.2}" rx="{r*.22}" ry="{r*.12}" fill="#fff" opacity=".16"/>'+L(x+r*.16*math.sin(a),y-r*.16*math.cos(a),x+r*.5*math.sin(a),y-r*.5*math.cos(a),'#fff',r*.07)
def kcream(x,y,r,ang=20):
    a=math.radians(ang);return f'<g filter="url(#drop)">{fluted(x,y,r,24,"url(#creamside)","#8d8160")}</g><circle cx="{x}" cy="{y}" r="{r*.8}" fill="url(#cream)" stroke="#b9ab84" stroke-width="1"/>'+L(x+r*.22*math.sin(a),y-r*.22*math.cos(a),x+r*.76*math.sin(a),y-r*.76*math.cos(a),'#2a251c',r*.09)
def ksilver(x,y,r):
    return f'<g filter="url(#drop)">{fluted(x,y,r,26,"#3a3a3b","#111")}</g><circle cx="{x}" cy="{y}" r="{r*.82}" fill="#c9c9c9"/><foreignObject x="{x-r*.82}" y="{y-r*.82}" width="{r*1.64}" height="{r*1.64}"><div xmlns="http://www.w3.org/1999/xhtml" style="width:100%;height:100%;border-radius:50%;background:conic-gradient(#fff,#999 12%,#eee 25%,#8d8d8d 38%,#fafafa 50%,#9a9a9a 63%,#eee 76%,#949494 88%,#fff)"></div></foreignObject><circle cx="{x}" cy="{y-r*.6}" r="{r*.1}" fill="#111"/>'
def kblackpt(x,y,r):
    "Black pointer, seen from the front."
    return f'<g filter="url(#drop)"><circle cx="{x}" cy="{y}" r="{r}" fill="url(#captop)" stroke="#000"/><path d="M{x-r*.34} {y+r*1.12}Q{x} {y+r*1.3} {x+r*.34} {y+r*1.12}L{x+r*.36} {y-r*.35}Q{x+r*.2} {y-r*1.1} {x} {y-r*1.32}Q{x-r*.2} {y-r*1.1} {x-r*.36} {y-r*.35}Z" fill="url(#ptr)" stroke="#000" stroke-width="1"/></g><path d="M{x-r*.16} {y+r}V{y-r*.4}" stroke="#fff" stroke-opacity=".38" stroke-width="{r*.1}" stroke-linecap="round"/>'+L(x,y-r*.7,x,y-r*1.2,'#fff',r*.1)
def rocker(x,y,w,h): return R(x-w/2,y-h/2,w,h,3,'#050505','#cfcac0',1.5)+R(x-w/2+3,y-h/2+3,w-6,h/2-3,2,'#3a3a3a')+R(x-w/2+3,y,w-6,h/2-3,2,'#141414')
def bar(x,y0,y1,r=11):
    "Chrome bar in front of an Orange."
    return f'<g filter="url(#drop2)"><ellipse cx="{x}" cy="{y0}" rx="{r*1.9}" ry="{r*1.6}" fill="url(#steel)"/><ellipse cx="{x}" cy="{y1}" rx="{r*1.9}" ry="{r*1.6}" fill="url(#steel)"/>'+R(x-r,y0-4,2*r,y1-y0+8,r,'url(#chrome)')+'</g>'
DEFS='''<defs>
<filter id="drop" x="-40%" y="-40%" width="180%" height="190%"><feDropShadow dx="0" dy="4" stdDeviation="3.5" flood-color="#000" flood-opacity=".6"/></filter>
<filter id="drop2" x="-200%" y="-10%" width="500%" height="125%"><feDropShadow dx="5" dy="7" stdDeviation="6" flood-color="#000" flood-opacity=".55"/></filter>
<filter id="soft"><feGaussianBlur stdDeviation="7"/></filter><filter id="soft3"><feGaussianBlur stdDeviation="3"/></filter>
<radialGradient id="steel" cx=".4" cy=".3"><stop stop-color="#fff"/><stop offset=".45" stop-color="#b9b7b2"/><stop offset="1" stop-color="#5a5854"/></radialGradient>
<linearGradient id="chrome" x2="1" y2="0"><stop stop-color="#4b4a48"/><stop offset=".22" stop-color="#e9e8e5"/><stop offset=".38" stop-color="#fff"/><stop offset=".55" stop-color="#8f8d89"/><stop offset=".8" stop-color="#3d3b39"/><stop offset="1" stop-color="#96948f"/></linearGradient>
<radialGradient id="skirt" cx=".45" cy=".3" r=".8"><stop stop-color="#343435"/><stop offset=".6" stop-color="#151516"/><stop offset="1" stop-color="#050505"/></radialGradient>
<linearGradient id="cap" x2="0" y2="1"><stop stop-color="#555"/><stop offset="1" stop-color="#060606"/></linearGradient><linearGradient id="captop" x2=".3" y2="1"><stop stop-color="#4c4c4e"/><stop offset=".5" stop-color="#1c1c1d"/><stop offset="1" stop-color="#0a0a0a"/></linearGradient>
<linearGradient id="ptr" x2="1" y2="0"><stop stop-color="#0a0a0a"/><stop offset=".3" stop-color="#4a4a4c"/><stop offset=".55" stop-color="#1b1b1c"/><stop offset="1" stop-color="#040404"/></linearGradient>
<linearGradient id="cream" x2=".3" y2="1"><stop stop-color="#fffbe9"/><stop offset=".6" stop-color="#efe5c6"/><stop offset="1" stop-color="#d3c49b"/></linearGradient><linearGradient id="creamside" x2="0" y2="1"><stop stop-color="#efe6cb"/><stop offset="1" stop-color="#a3946b"/></linearGradient>
<linearGradient id="top" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".34"/><stop offset=".35" stop-color="#fff" stop-opacity=".12"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
<linearGradient id="fall" x2="0" y2="1"><stop stop-color="#000" stop-opacity="0"/><stop offset=".45" stop-color="#000" stop-opacity=".05"/><stop offset="1" stop-color="#000" stop-opacity=".38"/></linearGradient>
<linearGradient id="fallw" x2="0" y2="1"><stop stop-color="#7a3d08" stop-opacity="0"/><stop offset=".5" stop-color="#7a3d08" stop-opacity=".05"/><stop offset="1" stop-color="#5a2a04" stop-opacity=".36"/></linearGradient><linearGradient id="brass" x2="0" y2="1"><stop stop-color="#dcb562"/><stop offset=".5" stop-color="#cfa654"/><stop offset="1" stop-color="#b58d3f"/></linearGradient>
<linearGradient id="paper" x2=".2" y2="1"><stop stop-color="#f6f1e8"/><stop offset="1" stop-color="#ded6ca"/></linearGradient>
<linearGradient id="foot" x2="0" y2="1"><stop stop-color="#000"/><stop offset=".5" stop-color="#262626"/><stop offset="1" stop-color="#0c0c0c"/></linearGradient></defs>'''
class Amp:
    def __init__(s,key,wi,hi,texture,handle='hblack',hw=11.2,r=30,feet=True,light=1,edge=.62,warm=''):
        sh=warm or '#000'
        s.key=key;s.w,s.h=round(wi*U),round(hi*U);s.x=12;a,b=size(handle);s.hw=hw*U;hh=s.hw*b/a;s.y=round(hh*{'hblack':86/106,'htweed':69/86,'hgold':44/52}[handle])-1;s.W=s.w+24;ft=22 if feet else 6;s.H=s.y+s.h+ft+4;s.o=[];x,y,w,h=s.x,s.y,s.w,s.h
        if feet:
            for fx in (x+w*.075,x+w*.925-88): s.o.append(R(fx,y+h-8,88,ft+8,7,'url(#foot)'))
        s.o.append(f'<clipPath id="body"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"/></clipPath><g clip-path="url(#body)">'+im(texture+'.png',x,y,w,h)+R(x,y,w,34,0,'url(#top)')+R(x,y,w,h,0,'url(#fallw)' if warm else 'url(#fall)')+R(x-4,y-4,w+8,h+8,r+4,'none',sh,22,'filter="url(#soft)" opacity="%s"'%edge)+R(x+1,y+1.5,w-2,h,r,'none','#fff',2.4,f'opacity="{.22*light}"')+'</g>')
        s.handle=im(f'parts/{handle}.png',x+w/2-s.hw/2,0,s.hw,hh)
    def add(s,*t): s.o+=t;return s
    def recess(s,x,y,w,h,r=10,d=12,fill='#0b0b0b'):
        "An opening in the box, dark at its edge."
        return s.add(R(x-d/2,y-d/2,w+d,h+d,r+d/2,'none','#000',d,'filter="url(#soft3)" opacity=".75"'),R(x-3,y+h+3,w+6,2,1,'#fff',extra='opacity=".18"'),R(x,y,w,h,r,fill))
    def grille(s,x,y,w,h,cl,r=6,piping=None,pw=7):
        s.recess(x,y,w,h,r);i=f'g{len(s.o)}'
        s.add(f'<clipPath id="{i}"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"/></clipPath><g clip-path="url(#{i})">'+im(cl+'.png',x,y,w,h)+R(x,y,w,h,0,'url(#fall)','',0,'opacity=".55"')+R(x-8,y-10,w+16,h+22,r+6,'none','#000',34,'filter="url(#soft)" opacity=".72"')+'</g>')
        if piping: s.add(R(x+pw/2,y+pw/2,w-pw,h-pw,r,'none',piping,pw),R(x+pw/2-1,y+pw/2-1,w-pw,h-pw,r,'none','#fff',1.6,'opacity=".45"'),R(x+pw+1,y+pw+1,w-2*pw,h-2*pw,r-2,'none','#000',2.5,'opacity=".55"'))
        return s
    def html(s): return f'<!doctype html><meta charset=utf-8><style>@font-face{{font-family:Inter;src:url(inter.woff2);font-weight:100 900}}@font-face{{font-family:Lato;src:url(LB.ttf)}}*{{margin:0}}body{{background:transparent}}</style><svg xmlns="http://www.w3.org/2000/svg" width="{s.W}" height="{s.H}" viewBox="0 0 {s.W} {s.H}">{DEFS}{s.handle}{"".join(s.o)}</svg><script>window.done=false;Promise.all([document.fonts.load("700 20px Inter"),document.fonts.load("20px Lato")]).then(()=>window.done=true)</script>'
W_='#f4f2ec'
def panel_box(a,x,y,w,h,line,sw=4,r=8): a.recess(x,y,w,h,r,10,'#0c0c0d').add(R(x,y,w,h*.5,r,'#fff',extra='opacity=".045"'),R(x+sw,y+sw,w-2*sw,h-2*sw,r-3,'none',line,sw))
# ---- los amplis ----
def super_():
    a=Amp('fender-super-reverb-1965',25.2,24.4,'blk_l');x,y,w=a.x+54,a.y+72,a.w-108;k=w/877;h=70*k;panel_box(a,x,y,w,h,W_)
    X=lambda v:x+(v-983)*k;cy=y+h*.42;ty=y+h*.88;a.add(L(X(1234),y+4,X(1234),y+h-4,W_,4))
    for g,n in((1028,'NORMAL'),(1277,'VIBRATO')):
        for i,d in enumerate((-16,17)): a.add(part('jack',X(g+d),y+h*.45,21*k),T(str(i+1),X(g+d),y+h*.22,10*k,W_))
        a.add(T(n,X(g),y+h*.80,10.5*k,W_,800))
        a.add(T('BRIGHT',X(g+46),y+h*.29,6.6*k,W_),rocker(X(g+46),y+h*.52,11*k,19*k))
    for i,(p,n) in enumerate(zip((1111,1158,1205,1358,1405,1451,1498,1545,1591,1638),'VOLUME TREBLE BASS VOLUME TREBLE MIDDLE BASS REVERB SPEED INTENSITY'.split())): a.add(kfender(X(p),cy,19.5*k,[0,-20,15,-10,20,0,-25,10,-15,0][i]),T(n,X(p),ty+2,7.2*k,W_))
    a.add(ink('super',X(1674),y+h*.10,112*k,W_),T('FENDER MUSICAL INSTRUMENTS',X(1731),y+h*.92,6.3*k,W_,sp=.06),part('lampred',X(1821),y+h*.42,30*k))
    gy=y+h+10;a.grille(x,gy,w,a.y+a.h-54-gy,'silver');return badge(a,x+62,gy+62)
def badge(a,x,y,n='fender',w=300): 
    b,c=size(n);return a.add('<g filter="url(#drop2)">'+im(f'parts/{n}.png',x,y,w,w*c/b)+'</g>')
def pano():
    a=Amp('fender-pano-verb',26.6,25.6,'blk_l');Y='#ffd60a';x,y,w=a.x+54,a.y+66,a.w-108;k=w/1852;h=126*k;panel_box(a,x,y,w,h,Y,5)
    X=lambda v:x+(v-25)*k;cy=y+h*.40;ty=y+h*.90
    for v in(656,1168): a.add(L(X(v),y+5,X(v),y+h-5,Y,6))
    a.add(part('jack',X(90),y+h*.46,44*k),T('3',X(90),y+h*.23,19*k,Y,800),T('INPUT',X(88),ty,20*k,Y,800))
    for p,n in zip((186,286,387,488,587,721,821,922,1023,1235,1336),'DRIVE VOLUME TREBLE MIDDLE BASS MIX DWELL TREBLE BASS INTENSITY SPEED'.split()): a.add(ksilver(X(p),cy,27*k),scale_no(X(p),cy,37*k,9.5*k,Y),T(n,X(p),ty,13.5*k,Y,800))
    for p,t,b,n in((1105,'SPLIT','FULL','REVERB'),(1416,'MONO','STEREO','TREMOLO')): a.add(T(t,X(p),y+h*.25,12*k,Y,800),rocker(X(p),y+h*.45,22*k,34*k),T(b,X(p),y+h*.70,12*k,Y,800),T(n,X(p),ty,13.5*k,Y,800))
    a.add(ink('tower',X(1475),y+h*.10,268*k,Y),ink('pano',X(1500),y+h*.28,232*k,W_),part('lampamber',X(1798),y+h*.45,60*k))
    gy=y+h+10;a.grille(x,gy,w,a.y+a.h-54-gy,'silver2');return badge(a,x+64,gy+56,'fender_y',330)
def deluxe():
    a=Amp('fender-deluxe-tweed-1957',20,16.2,'tweed_t','htweed',5.9,34,edge=.5,warm='#5c2c00');x,y=a.x+58,a.y+112;w=a.w-116;h=a.h-112-104
    a.add(R(a.x+46,a.y+36,a.w-92,a.h-72,16,'none','#000',2.5,'opacity=".28"'),R(a.x+47.5,a.y+38,a.w-95,a.h-73,16,'none','#fff',1.4,'opacity=".25"'))
    a.grille(x,y,w,h,'ox',4);b,c=size('deluxe');pw=300;ph=pw*c/b;px=a.x+a.w/2-pw/2;py=a.y+30
    a.add(f'<clipPath id="pl"><rect x="{px}" y="{py}" width="{pw}" height="{ph}" rx="8"/></clipPath><g filter="url(#drop)"><g clip-path="url(#pl)">'+im('parts/deluxe.png',px-pw*.028,py-ph*.10,pw*1.056,ph*1.20)+'</g></g>')
    for sx in(a.x+92,a.x+a.w-92):
        for sy in(a.y+70,a.y+a.h-54): a.add(screw(sx,sy,10))
    return a
def bassman():
    a=Amp('fender-bassman-blonde',22.25,8.9,'blonde','hblack',10.4,32,edge=.5,warm='#6b4a1c');x,y,w=a.x+52,a.y+62,a.w-104;k=w/1815;h=172*k;panel_box(a,x,y,w,h,W_)
    X=lambda v:x+(v-45)*k;cy=y+h*.42;ty=y+h*.89
    for v in(635,1228): a.add(L(X(v),y+4,X(v),y+h-4,W_,4))
    for g in(168,746):
        for i,d in enumerate((-39,39)): a.add(part('jack',X(g+d),y+h*.44,54*k),T(str(i+1),X(g+d),y+h*.19,20*k,W_))
    a.add(T('BASS',X(166),y+h*.75,19*k,W_,800),T('INSTRUMENT',X(166),y+h*.88,19*k,W_,800),T('NORMAL',X(744),y+h*.82,22*k,W_,800))
    for i,(p,n) in enumerate(zip((315,437,563,898,1020,1142,1310),'VOLUME TREBLE BASS VOLUME TREBLE BASS PRESENCE'.split())): a.add(kcream(X(p),cy,36*k,[10,-30,30,0,60,-40,25][i]),scale_no(X(p),cy,51*k,14*k,W_),T(n,X(p),ty+3,16*k,W_))
    a.add(ink('bassman',X(1432),y+h*.10,262*k,W_),ink('amp',X(1528),y+h*.47,120*k,W_),T('FENDER ELECT. INST. CO.',X(1556),y+h*.93,12*k,W_,sp=.08),part('lampred',X(1762),y+h*.40,68*k),T('DESIGN &amp; CIRCUITS',X(1762),y+h*.80,9*k,W_),T('PATENTED',X(1762),y+h*.90,9*k,W_))
    gy=y+h+12;a.grille(x,gy,w,a.y+a.h-44-gy,'wheat');return badge(a,x+62,gy+44,'fender',250)
def marshall(key,wi,hi,jtm):
    a=Amp(key,wi,hi,'blk_m','hgold',9.7,26);G='#cfa64e';x,y,w,h=a.x,a.y,a.w,a.h;pw=min(w*.70,w-420) if not jtm else w*.68;ph=2.35*U;px=x+w/2-pw/2+(0 if jtm else -w*.03);py=y+h-ph-30
    m=30;d=f'M{px-8} {y+h-m}H{x+m+10}Q{x+m} {y+h-m} {x+m} {y+h-m-10}V{y+m+10}Q{x+m} {y+m} {x+m+10} {y+m}H{x+w-m-10}Q{x+w-m} {y+m} {x+w-m} {y+m+10}V{y+h-m-10}Q{x+w-m} {y+h-m} {x+w-m-10} {y+h-m}H{px+pw+8}'
    for c,t,sw,op in(('#000',3,8,.7),(G,0,5.5,1),('#fff0b8',-1.2,1.5,.7)): a.add(f'<path d="{d}M{x+m} {y+h*.36}H{x+w-m}" transform="translate(0 {t})" stroke="{c}" stroke-width="{sw}" fill="none" opacity="{op}"/>')
    a.recess(px,py,pw,ph,16,16,'url(#brass)').add(R(px+2,py+2,pw-4,ph-4,14,'none','#fff3c4',2,'opacity=".45"'))
    k=pw/1845;X=lambda v:px+(v-45)*k;B='#2a2114';cy=py+ph*.47;z=20*k*1.25
    a.add(part('tmar',X(222),cy,70*k),part('tmar',X(335),cy,70*k),T('OFF',X(222),py+ph*.17,z,B),T('ON',X(222),py+ph*.90,z,B),T('STANDBY',X(335),py+ph*.17,z,B),T('ON',X(335),py+ph*.90,z,B),part('redsq',X(446),cy,54*k),T('INDICATOR',X(452),py+ph*.90,z*.85,B))
    if jtm: a.add(R(X(58),cy-17*k,100*k,36*k,2,'#2a2114'),T('J.T.M.',X(108),cy+10*k,25*k,'#e3c57d',800,sp=.06))
    else: a.add(T('MK II',X(115),cy-6*k,23*k,B,800),T('SUPER',X(115),cy+20*k,19*k,B,800),T('BASS',X(115),cy+42*k,19*k,B,800))
    for p,n in zip((612,783,948,1118,1290,1456),['PRESENCE','BASS','MIDDLE','TREBLE']+(['LOUDNESS 1','LOUDNESS 2'] if jtm else ['VOLUME I','VOLUME II'])):
        up=not(jtm and n[0]=='L');a.add(part('kmar',X(p),cy,82*k),T(n,X(p),py+ph*(.17 if up else .92),z*(1 if up else .82),B))
        for s,dx,dy in(('0',-28,.76),('10',30,.76),('2',-58,.5),('8',58,.5),('4',-28,.27),('6',30,.27)): a.add(T(s,X(p+dx),py+ph*dy,15*k*1.2,B,600))
    for jx in(1622,1786):
        for jy in(.30,.68): a.add(part('jmar',X(jx),py+ph*jy,68*k))
    a.add(T('INPUTS',X(1704),py+ph*.52,z*.95,B),T('1',X(1622),py+ph*.96,z*.9,B),T('2',X(1786),py+ph*.96,z*.9,B))
    lw=(5.1 if jtm else 5.6)*U;b,c=size('marshall');lx=x+w/2-lw/2+(0 if jtm else -w*.02);ly=y+30+(h*.36-30-lw*c/b)/2+6
    return a.add(ink('marshall',lx+3,ly+6,lw,'rgba(0,0,0,.75)','filter="url(#soft3)"'),ink('marshall',lx,ly+2,lw,'#8f7a4c'),ink('marshall',lx,ly,lw,'linear-gradient(#fdf4da,#e9d5a4)'))
def orange_box(key,wi,hi):
    a=Amp(key,wi,hi,'org','hblack',10.2,30,edge=.5,warm='#5a1700');x,y,w,h=a.x,a.y,a.w,a.h;m=84;px,py,pw,ph=x+m,y+78,w-2*m,h-156
    a.recess(px,py,pw,ph,12,26,'url(#paper)').add(R(px+13,py+13,pw-26,ph-26,12,'none','#15120f',3.5))
    for sx in(0,1):
        for sy in(0,1):
            c=112;a.add(f'<g filter="url(#drop)" transform="translate({x-3 if not sx else x+w+3} {y-3 if not sy else y+h+3}) scale({-1 if sx else 1} {-1 if sy else 1})">'+im('parts/corner.png',-6,-14,c,c)+(R(0,0,c,c,30,'#000',extra='opacity="0"'))+'</g>')
    a.add(bar(px+44,py+44,py+ph-44),bar(px+pw-44,py+44,py+ph-44));return a,px+92,py+32,pw-184,ph-64
OR='#f07c12';K='#14110e'
def ko(a,x,y,r,big=True):
    n=10
    for i in range(n+1):
        t=math.radians(-150+300*i/n);a.add(L(x+r*1.06*math.sin(t),y-r*1.06*math.cos(t),x+r*1.3*math.sin(t),y-r*1.3*math.cos(t),K,r*.07+1))
    a.add(part('kbig' if big else 'ksmall',x,y,2*r))
def P_(d,c=K,w=3.4,f='none'): return f'<path d="{d}" stroke="{c}" stroke-width="{w}" fill="{f}" stroke-linejoin="round" stroke-linecap="round"/>'
def icon(n,x,y,s,c=K):
    g={'fuzzwave':'M-30 6q6 -30 10 0t10 0t9 0t8 0q3 -8 6 -4h16','up':'M0 -14l11 12h-6v16h-10v-16h-6z','down':'M0 14l11 -12h-6v-16h-10v16h-6z','mid':'M-34 -6h12v-7l13 13l-13 13v-7h-12zM34 -6h-12v-7l-13 13l13 13v-7h12zM-3 0a3 3 0 1 0 6 0a3 3 0 1 0 -6 0','speaker':'M-22 -6h8l10 -9v30l-10 -9h-8zM4 -6l22 -8M4 0h24M4 6l22 8','spkdown':'M-24 -6h8l10 -9v30l-10 -9h-8z','coil':'M-30 6a9 12 0 1 1 14 0a9 12 0 1 1 14 0a9 12 0 1 1 14 0a9 12 0 1 1 14 0','saw':'M-28 6l8 -12l7 14l8 -16l7 15l8 -18l4 8M-26 12l50 -22m-10 -2l11 1l-5 10','sq':'M-24 8h6v-15h11v15h11v-15h11v15h8','sine':'M-22 0q7 -18 14 0t14 0t14 0','bolt':'M6 -18l-16 20h9l-5 16l17 -21h-9z','plug':'M-26 -5h30v10h-30zM4 -2h14v4h-14M18 0h9','fist':'M-26 -8h14q3 -7 10 -7h16q6 0 6 6v14q0 8 -8 8h-12q-8 0 -10 -7h-16M0 -8h20M4 0h16M4 7h14','echo':'M-28 12l14 -22l9 13l8 -11l16 20zM-30 -14l12 5l-13 4','bulb':'M-7 -12h14v14l-4 6h-6l-4 -6zM-4 8v8h8v-8','jackv':'M-4 -16h8v14h-8zM0 -2v16','fork':'M0 0'}[n]
    return f'<g transform="translate({x:.1f} {y:.1f}) scale({s})">{P_(g,c,3)}</g>'
clef=lambda s,x,y,z,c=K:f'<text x="{x:.1f}" y="{y:.1f}" font-size="{z}" font-family="DejaVu Sans" fill="{c}" text-anchor="middle">{s}</text>'
def gro():
    a,x,y,w,h=orange_box('orange-gro-100',22,10.3);k=w/1430;X=lambda v:x+(v-165)*k;Y=lambda v:y+(v-20)*k*.98
    a.add(R(X(168),Y(24),1430*k,270*k,20,'none',K,9),ink('orange',X(262),Y(68),800*k,K))
    b,c=size('crest');a.add(R(X(1352),Y(52),206*k,214*k,20,K),R(X(1364),Y(64),182*k,190*k,14,'#ece5da'),part('crest',X(1455),Y(159),172*k,sh=False))
    t,b2=Y(326),Y(576);H=b2-t
    a.add(R(X(187),t,665*k,H,16,OR,K,6),f'<path d="M{X(187)+16} {t}H{X(283)}V{b2}H{X(187)+16}Q{X(187)} {b2} {X(187)} {b2-16}V{t+16}Q{X(187)} {t} {X(187)+16} {t}Z" fill="{K}"/>',L(X(200),Y(396),X(272),Y(396),'#f6f1e8',3),L(X(283),Y(398),X(852),Y(398),K,4),R(X(900),t,445*k,H,16,OR,K,6),L(X(900),Y(398),X(1345),Y(398),K,4))
    a.add(icon('plug',X(234),Y(362),1.05*k*1.2,'#f6f1e8'),part('jack',X(236),Y(452),58*k),part('jack',X(236),Y(532),58*k),icon('fuzzwave',X(418),Y(364),1.45*k),clef('\U0001D122',X(598),Y(378),54*k),icon('down',X(638),Y(362),1.6*k),clef('\U0001D11E',X(745),Y(378),50*k),icon('up',X(782),Y(362),1.6*k),icon('fist',X(1030),Y(362),1.6*k),icon('speaker',X(1225),Y(362),1.7*k))
    for v,big in((425,1),(612,0),(760,0),(1022,1),(1222,1)): ko(a,X(v),Y(490),(66 if big else 38)*k,big)
    a.add(icon('echo',X(1405),Y(366),1.4*k),part('jack',X(1398),Y(452),56*k),part('jack',X(1398),Y(536),56*k),R(X(1462),t,100*k,H,16,K),icon('bolt',X(1512),Y(362),1.25*k,'#f6f1e8'),L(X(1476),Y(400),X(1548),Y(400),'#f6f1e8',3),part('lampred',X(1512),Y(452),62*k),part('toggle',X(1512),Y(536),62*k));return a
def rock():
    a,x,y,w,h=orange_box('orange-rockerverb-100-mkii',21.65,9.9);k=w/1645;X=lambda v:x+(v-95)*k
    lh=h*.44;a.add(R(x,y,w,lh,16,'none',K,6),ink('orange',x+36*k,y+lh*.15,lh*.70*size('orange')[0]/size('orange')[1],K))
    b,c=size('crest');q=lh*.80;a.add(R(x+w-q*1.02-34*k,y+lh*.10,q*1.02,q,8,'none',K,3),part('crest',x+w-q*.51-34*k,y+lh*.5,q*.93,sh=False),T('ROCKERVERB 100',X(1185),y+lh*.59,36*k,K,700,f='DejaVu Serif',sp=0))
    t=y+lh+16;H=y+h-t;Y=lambda v:t+(v-730)/288*H;W='#f6f1e8'
    a.add(R(X(95),t,340*k,H,14,K),R(X(440),t,258*k,H,14,OR,K,5),R(X(708),t,548*k,H,14,OR,K,5),R(X(1264),t,476*k,H,14,OR,K,5),f'<path d="M{X(1593)} {t}H{X(1740)-14}Q{X(1740)} {t} {X(1740)} {t+14}V{t+H-14}Q{X(1740)} {t+H} {X(1740)-14} {t+H}H{X(1593)}Z" fill="{K}"/>',L(X(100),Y(803),X(430),Y(803),W,3),L(X(440),Y(803),X(698),Y(803),K,3.5),L(X(708),Y(803),X(1256),Y(803),K,3.5),L(X(1264),Y(803),X(1593),Y(803),K,3.5),L(X(1598),Y(803),X(1735),Y(803),W,3))
    s=1.3*k;a.add(icon('bulb',X(134),Y(766),s,W),icon('speaker',X(216),Y(766),s,W),icon('sq',X(300),Y(757),s*.85,W),icon('sine',X(300),Y(780),s*.85,W),icon('spkdown',X(495),Y(766),s),icon('down',X(516),Y(766),s),icon('coil',X(638),Y(768),s*1.1),icon('speaker',X(768),Y(766),s),clef('\U0001D11E',X(870),Y(784),52*k),icon('up',X(900),Y(766),s),icon('mid',X(981),Y(766),s*1.05),clef('\U0001D122',X(1056),Y(784),52*k),icon('down',X(1096),Y(766),s),icon('saw',X(1195),Y(766),s*1.2),clef('\U0001D11E',X(1298),Y(784),52*k),icon('up',X(1326),Y(766),s),clef('\U0001D122',X(1388),Y(784),52*k),icon('down',X(1428),Y(766),s),icon('speaker',X(1528),Y(766),s),icon('jackv',X(1660),Y(766),s,W))
    for v in(131,215,298): a.add(part('toggle',X(v),Y(913),58*k))
    a.add(part('lampamber',X(382),Y(913),70*k),T('FULL',X(216),Y(836),21*k,W),T('STANDBY',X(216),Y(857),21*k,W),T('ON',X(133),Y(981),20*k,W),T('HALF',X(216),Y(981),20*k,W))
    for v,big in((500,1),(638,1),(767,1),(885,0),(981,0),(1076,0),(1195,1),(1314,0),(1408,0),(1528,1)): ko(a,X(v),Y(905),(52 if big else 35)*k,big)
    a.add(icon('sq',X(981),Y(990),s*.9),icon('sine',X(1428),Y(990),s*.9),part('jack',X(1660),Y(905),56*k));return a
def imperial():
    a=Amp('tone-king-imperial-mkii',22.5,9.3,'blk_l','hblack',10.2,26);C='#e9d9ae';x,y,w=a.x+30,a.y+48,a.w-60;k=w/1758;h=205*k;panel_box(a,x,y,w,h,C,4)
    X=lambda v:x+(v-72)*k;cy=y+h*.44;ty=y+h*.91
    for v in(218,574,686,1037,1163,1405): a.add(L(X(v),y+4,X(v),y+h-4,C,4))
    a.add(part('jack',X(147),cy,46*k),T('INSTRUMENT',X(146),ty,14*k,C,sp=.02))
    for x0,x1,n in((232,560,'LEAD CHANNEL'),(700,1024,'RHYTHM CHANNEL'),(1176,1394,'TREMOLO')):
        m=(x0+x1)/2;tw=len(n)*7;a.add(P_(f'M{X(x0)} {y+h*.14}l8 -8H{X(m-tw-6)}M{X(m+tw+6)} {y+h*.14-8}H{X(x1)-8}l8 8',C,2.5),T(n,X(m),y+h*.12,14.5*k,C,sp=.08))
    for p,n in zip((283,397,512,747,859,973,1102,1227,1340),'VOLUME TONE MID-BITE VOLUME TREBLE BASS REVERB SPEED DEPTH'.split()):
        r=54*k
        for i in range(11): t=math.radians(-150+30*i);a.add(f'<circle cx="{X(p)+r*math.sin(t):.1f}" cy="{cy-r*math.cos(t):.1f}" r="{2.6*k}" fill="{C}"/>')
        a.add(f'<circle cx="{X(p)}" cy="{cy}" r="{r}" fill="none" stroke="{C}" stroke-width="1.6" opacity=".65"/>',part('chick',X(p)+4*k,cy-6*k,82*k),T(n,X(p),ty,16.5*k,C,sp=.05))
    a.add(T('LEAD',X(629),y+h*.22,16*k,C,sp=.05),part('toggle',X(629),cy,56*k),T('RHYTHM',X(629),y+h*.76,16*k,C,sp=.05),ink('imperial',X(1462),y+h*.13,212*k,C),T('MK II',X(1572),y+h*.53,19*k,C,800,sp=.12),L(X(1470),y+h*.62,X(1674),y+h*.62,C,2),T('Tone King Amplifiers',X(1572),y+h*.77,14*k,C,sp=.06),T('Baltimore MD U.S.A.',X(1572),y+h*.88,11.5*k,C,sp=.06),part('lampamber',X(1748),cy,66*k))
    fy=y+h+8;fh=a.y+a.h-42-fy;a.recess(x,fy,w,fh,10,8,'#d9c69c').add(f'<clipPath id="fr"><rect x="{x}" y="{fy}" width="{w}" height="{fh}" rx="10"/></clipPath><g clip-path="url(#fr)">'+im('ivory.png',x,fy,w,a.h/a.w*w)+R(x,fy,w,fh,0,'url(#fallw)',extra='opacity=".5"')+'</g>',R(x+1,fy+1,w-2,fh-2,10,'none','#fff',2,'opacity=".4"'))
    a.grille(x+62,fy+34,w-124,fh-68,'silver3',34);return a.add('<g filter="url(#drop2)">'+im('parts/tk.png',x+w-62-250,fy+fh/2-76,226,142.5)+'</g>')
def tworock():
    a=Amp('two-rock-crs',20.65,10.7,'blk_l','hblack',9.2,30);x,y,w=a.x+58,a.y+66,a.w-116;k=w/1810;h=262*k;a.recess(x,y,w,h,8,14,'#131112').add(R(x,y,w,h*.5,8,'#fff',extra='opacity=".04"'))
    X=lambda v:x+(v-30)*k;W=W_;a.add(part('jack',X(166),y+h*.52,58*k),T('INPUT',X(163),y+h*.28,19*k,W))
    for p,n,s in((302,'FET GAIN','FET'),(434,'TREBLE','BRIGHT'),(566,'MIDDLE','MID'),(698,'BASS','DEEP'),(828,'GAIN','EQ 1/2'),(954,'MASTER','GAIN STR.'),(1080,'SEND','BYPASS'),(1202,'RETURN',''),(1326,'CONTOUR','')):
        a.add(kblackpt(X(p),y+h*.72,33*k),T(n,X(p),y+h*.49,18.5*k,W))
        if s: a.add(T(s,X(p),y+h*.12,14*k,W),part('toggle',X(p),y+h*.27,34*k))
    a.add(T('REVERB',X(1141),y+h*.38,16*k,W),ink('tworock_s',X(1424),y+h*.15,172*k,W),ink('classic',X(1450),y+h*.35,112*k,W),ink('reverb',X(1443),y+h*.53,110*k,W),ink('signature',X(1437),y+h*.73,110*k,W),T('ON',X(1650),y+h*.24,17*k,W),part('toggle',X(1650),y+h*.45,60*k),T('STANDBY',X(1640),y+h*.72,16*k,W),part('lampviolet',X(1738),y+h*.47,70*k))
    a.add(R(x,y+h-3,w,9,2,'#d8d7d3'),R(x,y+h-3,w,2.5,1,'#fff'))
    gy=y+h+44;gh=a.y+a.h-52-gy;a.grille(x,gy,w,gh,'dark',8,'#e4e2dc',7);lw=w*.30;b,c=size('tworock');lx=x+w/2-lw/2;ly=gy+gh/2-lw*c/b/2
    a.add(ink('tworock',lx+4,ly+8,lw,'rgba(0,0,0,.85)','filter="url(#soft3)"'),ink('tworock',lx,ly+3,lw,'#77746f'),ink('tworock',lx,ly,lw,'linear-gradient(#fff,#cfcdc8)'))
    for sx in(0,1):
        c=70;q=f'M0 0H{c}V26Q{c} 34 {c-10} 36Q40 42 36 {c-10}Q34 {c} 26 {c}H0Z';a.add(f'<g clip-path="url(#body)"><g filter="url(#drop)" transform="translate({a.x if not sx else a.x+a.w} {a.y}) scale({-1 if sx else 1} 1)"><path d="{q}" fill="url(#steel)"/><path d="M8 30Q10 8 34 7H62" stroke="#fff" stroke-width="4" fill="none" opacity=".7" stroke-linecap="round"/></g></g>',screw(a.x+20 if not sx else a.x+a.w-20,a.y+21,5))
    return a
def matchless():
    a=Amp('matchless-phoenix-35',21.5,9.5,'blk_c','hblack',8.8,22);x,y,w,h=a.x,a.y,a.w,a.h;m=48;W='#e9e8e4';a.add(R(x+m,y+44,w-2*m,h-92,8,'none','#000',9,'opacity=".7"'),R(x+m,y+42,w-2*m,h-92,8,'none','#d3d1cb',5),R(x+m,y+41,w-2*m,h-92,8,'none','#fff',1.4,'opacity=".6"'))
    pw=w*.77;k=pw/1740;px=x+w/2-pw/2;py=y+58;ph=232*k;a.recess(px,py,pw,ph,14,14,'#111213').add(R(px,py,pw,ph*.5,14,'#fff',extra='opacity=".04"'))
    X=lambda v:px+(v-55)*k;cy=py+ph*.56;a.add(part('jack',X(105),py+ph*.30,60*k),part('jack',X(105),py+ph*.74,60*k),T('CH1',X(165),py+ph*.33,15*k,W),T('CH2',X(172),py+ph*.77,15*k,W))
    for p,n in((250,'VOLUME'),(406,'BASS'),(564,'TREBLE'),(874,'VOLUME'),(1030,'TONE'),(1342,'CUT'),(1499,'MASTER')): a.add(part('chick',X(p)+3*k,cy-4*k,98*k),T(n,X(p),py+ph*.19,18*k,W))
    a.add(ink('phoenix',X(712),py+ph*.80,360*k,W))
    for d in(-11,0,11): a.add(L(X(1264+d),py+ph*.26,X(1264+d),py+ph*.82,W,1.8))
    for p,t,b in((1632,'OPERATE','STAND-BY'),(1738,'ON','OFF')): a.add(part('toggle',X(p),cy-6*k,74*k),T(t,X(p),py+ph*.19,17*k,W),T(b,X(p),py+ph*.92,17*k,W))
    bw=w*.44;bh=bw*.215;bx=x+w/2-bw/2;by=py+ph+(y+h-52-py-ph)/2-bh/2;a.add('<g filter="url(#drop2)">'+R(bx,by,bw,bh,5,'#17181a')+'</g>',R(bx,by,bw,bh*.5,5,'#fff',extra='opacity=".05"'),R(bx+1,by+1,bw-2,bh-2,5,'none','#555',1.5),T('MATCHLESS',x+w/2,by+bh*.70,bh*.60,'#000',400,f='DejaVu Serif',sp=.02,extra='opacity=".8" transform="translate(2 4)"'),T('MATCHLESS',x+w/2,by+bh*.70,bh*.60,'#dcdbd6',400,f='DejaVu Serif',sp=.02))
    for sx in(bx+20,bx+bw-20):
        for sy in(by+18,by+bh-18): a.add(screw(sx,sy,6))
    return a
def vox():
    a=Amp('vox-ac30',27.6,9.7,'blk_l','hgold',8.6,26);x,y,w,h=a.x,a.y,a.w,a.h;a.grille(x+58,y+60,w-116,h-118,'dia',14,'#efe3bf',9);lw=3.5*U;lx,ly=x+58+62,y+60+44
    a.add(ink('vox',lx+3,ly+6,lw,'rgba(0,0,0,.8)','filter="url(#soft3)"'),ink('vox',lx,ly+3,lw,'#6d5320'),ink('vox',lx,ly,lw,'linear-gradient(#f7dd92,#c79a45)'))
    for sx in(0,1):
        for sy in(0,1): a.add(f'<g filter="url(#drop)" transform="translate({x-2 if not sx else x+w+2} {y-2 if not sy else y+h+2}) scale({-1 if sx else 1} {-1 if sy else 1})">'+im('parts/corner.png',-4,-10,78,78)+'</g>')
    return a
A={'super':super_,'pano':pano,'deluxe':deluxe,'bassman':bassman,'jtm':lambda:marshall('marshall-jtm50-1967',26,9.6,1),'sb':lambda:marshall('marshall-super-bass-1968',29.1,10.6,0),'gro':gro,'rock':rock,'imperial':imperial,'tworock':tworock,'matchless':matchless,'vox':vox}
def big(f,k=1.7):
    "The same thread as in the cabinets, that are drawn at a smaller scale."
    return lambda w,h,r:np.asarray(Image.fromarray((np.clip(f(int(w/k)+1,int(h/k)+1,r),0,1)*255).astype('uint8')).resize((w,h),Image.LANCZOS),float)/255
def one(i): f,a=JOBS[i];f(*a)
def textures():
    from multiprocessing import get_context
    j=[(tex,('blk_l',1720,1640,(.165,.165,.172),9,1.15,.60)),(tex,('blk_m',1880,690,(.145,.148,.16),8,1.0,.42,7)),(tex,('blk_c',1390,620,(.125,.126,.132),17,1.25,.85,9)),(tex,('org',1420,670,(1.0,.47,.06),4.5,.32,.10,4)),(tex,('blonde',1440,590,(1.0,.945,.81),4.5,.26,.06,5)),(tex,('ivory',1400,600,(.98,.91,.75),4.5,.24,.05,6)),(tweed,('tweed_t',1300,1050))]
    def oxb(w,h,r):
        c=cabs.threads(w,h,4,[(.36,.15,.115),(.29,.115,.09)],[(.33,.13,.10)],r);y,x=np.mgrid[:h,:w];t=(y+1.2*blur(r.standard_normal((h,w)),12)*12)%13;m=np.clip(1-((t-6)/1.7)**2,0,1)[...,None]**.5*(.62+.38*np.cos(x*2*np.pi/8+(y//13)*np.pi))[...,None];return c*(1-m)+np.array([.86,.62,.33])*m
    v=lambda w,h,r:cabs.diamonds(w,h,r,94,150)*np.array([.86,.98,.9])
    j+=[(cloth,(n,f,w,h)) for n,f,w,h in(('silver',big(cabs.silver),1510,1300),('silver2',big(cabs.silver),1600,1400),('silver3',big(cabs.silver),1260,240),('wheat',big(cabs.wheat),1320,340),('ox',oxb,1170,820),('dia',v,1650,500),('dark',lambda w,h,r:cabs.threads(w,h,5,[(.17,.17,.17),(.12,.12,.12)],[(.09,.09,.09)],r,.7),1210,300))]
    global JOBS;JOBS=j
    with get_context('fork').Pool(3) as p: p.map(one,range(len(j)),chunksize=1)
if __name__=='__main__':
    n=sys.argv[1:]
    if 'tex' in n: n.remove('tex');textures()
    jobs=[]
    for i in n or A:
        a=A[i]();(S/'amps'/f'{i}.html').write_text(a.html());jobs.append(dict(page=f'amps/{i}.html',out=f'amps/{i}.png',w=a.W,h=a.H));(S/'amps'/f'{i}.key').write_text(a.key)
    json.dump(jobs,open(S/'j.json','w'))
