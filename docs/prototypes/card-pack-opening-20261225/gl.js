// Small WebGL2 layer for the pack mockup: vector maths, meshes and shaders.
// No library, so the shaders can move to the PC app's own GL pass later.
'use strict';

const V = {
  add: (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]],
  sub: (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
  mul: (a, s) => [a[0] * s, a[1] * s, a[2] * s],
  mix: (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t],
  dot: (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2],
  cross: (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]],
  len: a => Math.hypot(...a),
  norm: a => { const l = Math.hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; },
};

// Quaternions as [x, y, z, w].
const Q = {
  id: () => [0, 0, 0, 1],
  axis(axis, angle) { const s = Math.sin(angle / 2), a = V.norm(axis); return [a[0] * s, a[1] * s, a[2] * s, Math.cos(angle / 2)]; },
  mul(a, b) {
    return [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
      a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
  },
  euler(x = 0, y = 0, z = 0) { return Q.mul(Q.axis([0, 0, 1], z), Q.mul(Q.axis([0, 1, 0], y), Q.axis([1, 0, 0], x))); },
  slerp(a, b, t) {
    let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if (d < 0) { b = b.map(v => -v); d = -d; }
    let s = 1 - t, u = t;
    if (d < 0.9995) { const o = Math.acos(d), n = Math.sin(o); s = Math.sin((1 - t) * o) / n; u = Math.sin(t * o) / n; }
    const q = a.map((v, i) => v * s + b[i] * u), l = Math.hypot(...q);
    return q.map(v => v / l);
  },
  rot(q, v) { const u = [q[0], q[1], q[2]], t = V.mul(V.cross(u, v), 2); return V.add(V.add(v, V.mul(t, q[3])), V.cross(u, t)); },
  inv: q => [-q[0], -q[1], -q[2], q[3]],
  // Rotation whose columns are the given orthonormal axes.
  basis(x, y, z) {
    const t = x[0] + y[1] + z[2];
    if (t > 0) { const s = Math.sqrt(t + 1) * 2; return [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, s / 4]; }
    if (x[0] > y[1] && x[0] > z[2]) { const s = Math.sqrt(1 + x[0] - y[1] - z[2]) * 2; return [s / 4, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]; }
    if (y[1] > z[2]) { const s = Math.sqrt(1 + y[1] - x[0] - z[2]) * 2; return [(y[0] + x[1]) / s, s / 4, (z[1] + y[2]) / s, (z[0] - x[2]) / s]; }
    const s = Math.sqrt(1 + z[2] - x[0] - y[1]) * 2; return [(z[0] + x[2]) / s, (z[1] + y[2]) / s, s / 4, (x[1] - y[0]) / s];
  },
};

const M = {
  trs(p, q, s = 1) {
    const x = Q.rot(q, [s, 0, 0]), y = Q.rot(q, [0, s, 0]), z = Q.rot(q, [0, 0, s]);
    return [...x, 0, ...y, 0, ...z, 0, ...p, 1];
  },
  mul(a, b) {
    const o = new Array(16);
    for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
    return o;
  },
  persp(fov, aspect, n, f) { const t = 1 / Math.tan(fov / 2); return [t / aspect, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, 2 * f * n / (n - f), 0]; },
};

// ---------------------------------------------------------------- shaders

// Reflections come from a photo-studio set-up that moves with the camera:
// a large key softbox, two strip lights and a dim room.
const STUDIO = `
float hash(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
float noise(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f);
  return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y); }
float fbm(vec2 p){ return noise(p)*.5+noise(p*2.1+7.)*.27+noise(p*4.3+3.)*.15+noise(p*8.7)*.08; }
float softbox(vec3 r, vec3 d, vec2 size, float soft){
  float t=dot(r,d); if(t<=.02) return 0.;
  vec3 u=normalize(cross(vec3(.0,1.,.0001),d)), v=cross(d,u);
  vec2 p=abs(vec2(dot(r,u),dot(r,v))/t)-size;
  return smoothstep(soft,-soft,max(p.x,p.y));
}
vec3 studio(vec3 r){
  vec3 c=mix(vec3(.10,.098,.105),vec3(.30,.305,.33),smoothstep(-.8,1.,r.y));
  c+=vec3(1.55,1.48,1.38)*softbox(r,normalize(vec3(-.55,.72,.62)),vec2(.50,.26),.10);
  c+=vec3(.70,.82,1.08)*softbox(r,normalize(vec3(.92,.10,.40)),vec2(.10,.75),.07);
  c+=vec3(.95,.62,.50)*softbox(r,normalize(vec3(-.95,-.28,.35)),vec2(.09,.55),.10);
  c+=vec3(.42)*softbox(r,normalize(vec3(.25,-.85,.5)),vec2(.55,.10),.14);
  return c;
}
vec3 spectrum(float t){ vec3 c=.5+.5*cos(6.28318*(t+vec3(0.,.33,.67))); return c*c*(3.-2.*c); }
float luma(vec3 c){ return dot(c,vec3(.3,.59,.11)); }
`;

// One uniform decides the torn line for body and strip, so they always meet.
const TEAR = `
uniform float uTear[17]; uniform float uP;
float tearLine(float u){
  float x=clamp(u,0.,1.)*16.; int i=int(min(floor(x),15.)); float f=x-float(i); f=f*f*(3.-2.*f);
  return mix(uTear[i],uTear[i+1],f)+(noise(vec2(u*46.,3.))-.5)*.0060+(noise(vec2(u*170.,9.))-.5)*.0030;
}`;

const PACK_VS = `#version 300 es
precision highp float;
layout(location=0) in vec2 aUv;
uniform mat4 uModel,uView,uProj; uniform vec2 uSize;
uniform float uSide,uStrip,uOpen,uCurl,uCurlMax,uPuff,uSquash;
uniform highp sampler2D uFoil;
${STUDIO}${TEAR}
out vec2 vUv; out vec3 vPos; out vec3 vN; out vec3 vT; out vec3 vB;
vec3 place(vec2 uv){
  float a=abs(2.*uv.x-1.), b=abs(2.*uv.y-1.)/.93;
  float across=1.-pow(a,2.6), along=smoothstep(0.,.42,1.-min(b,1.));
  float z=.0035+uPuff*across*along*(1.-.22*uSquash*(1.-a));
  float x=(uv.x-.5)*uSize.x*(1.-.040*along);
  float y=(uv.y-.5)*uSize.y;
  // The mouth: front and back sheets part under the torn line.
  float m=smoothstep(.46,.93,uv.y)*uOpen;
  z+=m*(1.-pow(a,2.))*(uSide>0.?.17:.10);
  y-=m*m*(1.-a*a)*(uSide>0.?.060:.0)+m*(uSide>0.?1.:-.6)*sin(uv.x*23.+1.3)*.007*(1.-a*a);
  x*=1.-.05*m;
  vec3 p=vec3(x,y,uSide*z);
  if(uStrip>.5){
    float s=(uP-uv.x)*uSize.x;
    if(s>0.){
      float x0=(uP-.5)*uSize.x, ang=min(s/uCurl,uCurlMax), rest=s-ang*uCurl;
      vec2 q=vec2(-sin(ang)*uCurl-cos(ang)*rest,(1.-cos(ang))*uCurl+sin(ang)*rest);
      p.x=x0+q.x+p.z*sin(ang); p.z=p.z*cos(ang)+q.y;
      p.y-=max(0.,s-.10)*.13; p.z+=s*s*.06;
    }
  }
  return p;
}
void main(){
  vec2 e=vec2(.006,.004);
  vec3 p=place(aUv), dx=place(aUv+vec2(e.x,0.))-place(aUv-vec2(e.x,0.)), dy=place(aUv+vec2(0.,e.y))-place(aUv-vec2(0.,e.y));
  mat4 mv=uView*uModel;
  vT=mat3(mv)*normalize(dx); vB=mat3(mv)*normalize(dy);
  vN=mat3(mv)*normalize(cross(dx,dy))*uSide;
  vec4 w=mv*vec4(p,1.); vPos=w.xyz; vUv=aUv; gl_Position=uProj*w;
}`;

const PACK_FS = `#version 300 es
precision highp float;
in vec2 vUv; in vec3 vPos; in vec3 vN; in vec3 vT; in vec3 vB; out vec4 o;
uniform sampler2D uFoil,uPrint; uniform float uSide,uStrip,uDim,uCrush,uHover,uHeat; uniform vec3 uHeatColor;
${STUDIO}${TEAR}
void main(){
  float line=tearLine(vUv.x);
  if(uStrip>.5){ if(vUv.y<line) discard; } else if(vUv.y>line) discard;
  // Pinking-shear edge on both seals.
  float saw=abs(fract(vUv.x*30.)-.5)*2.*.0085;
  float edge=min(vUv.y,1.-vUv.y); if(edge<saw) discard;
  if(abs(vUv.y-.915)<(.020-vUv.x)*.55) discard;                       // tear notch
  vec4 f=texture(uFoil,uSide>0.?vUv:vec2(1.-vUv.x,vUv.y)+vec2(.37,0.)*0.);
  vec2 n=(f.xy-.5)*2.*(1.+uCrush*.9)*smoothstep(.056,.082,edge);
  vec3 N=normalize(vN), T=normalize(vT), B=normalize(cross(N,T));
  bool inner=dot(N,-vPos)<0.;
  if(inner) N=-N;
  N=normalize(N+T*n.x*.80+B*n.y*.68);
  vec3 E=normalize(-vPos), R=reflect(-E,N); float ndv=max(dot(N,E),0.);
  vec3 env=studio(R); float fres=pow(1.-ndv,4.);
  vec3 col;
  vec2 tilt=vec2(dot(E,T),dot(E,B));
  if(inner){
    float g=noise(vUv*vec2(600.,14.))*.12;
    col=vec3(.70,.71,.74)*(.10+env*(.92+g));
  }else{
    vec2 uv=uSide>0.?vUv:vec2(1.-vUv.x,vUv.y);
    vec4 pr=texture(uPrint,uSide>0.?vec2(uv.x*.5,uv.y):vec2(.5+uv.x*.5,uv.y));
    vec3 ink=pr.rgb*pr.rgb*.55+pr.rgb*.45; float bare=1.-pr.a;           // alpha 0 leaves bare holographic film
    float w=vUv.x*.9+vUv.y*1.7+tilt.x*1.15+tilt.y*1.5+n.x*.35+n.y*.3;
    vec3 rainbow=spectrum(w*1.35);
    vec3 film=mix(vec3(.93,.92,.90),.35+.65*rainbow,.42)*(.42+env*.86)+rainbow*pow(luma(env),1.6)*.20;
    vec3 diffuse=ink*(.54+.48*max(dot(N,normalize(vec3(-.42,.62,.66))),0.));
    vec3 metal=diffuse+ink*env*.46+env*(.130+fres*.50)+ink*rainbow*luma(env)*.16;
    col=mix(metal,film,bare);
    col*=mix(1.,f.w*1.12,.75);
    // Heat-pressed ribs of the seals.
    float seal=smoothstep(.0615,.0585,edge);
    if(seal>0.){ float rib=sin(vUv.x*6.28318*46.); vec3 Ns=normalize(N+T*rib*.75); vec3 es=studio(reflect(-E,Ns)); col=mix(col,mix(vec3(.90,.89,.88),ink,.12)*(.36+es*.95)+rainbow*luma(es)*.10,seal*.88); }
    float groove=smoothstep(.0022,.0,abs(edge-.0605)); col*=1.-.45*groove;
  }
  // White core and stretched film along the tear.
  float torn=step(vUv.x,uP);
  float d=abs(vUv.y-line);
  col=mix(col,vec3(.93,.92,.90)*(.45+luma(env)*.6),torn*smoothstep(.0060,.0015,d+(noise(vUv*vec2(240.,3.))-.5)*.004));
  // Light that leaks from the mouth ahead of the cards.
  col+=uHeatColor*uHeat*torn*(uStrip>.5?.0:1.)*smoothstep(.16,.0,line-vUv.y)*(inner?1.25:.32);
  col*=uDim*(1.+uHover*.10);
  col=col/(1.+max(col-.86,0.)*.75);
  o=vec4(col,1.);
}`;

const CARD_VS = `#version 300 es
precision highp float;
layout(location=0) in vec2 aUv;
uniform mat4 uModel,uView,uProj; uniform vec2 uSize; uniform vec3 uBend; uniform vec4 uPeel; uniform float uPeelR,uPeelOn,uLift;
out vec2 vUv; out vec3 vPos; out vec3 vN; out vec3 vT; out vec3 vB; out float vFold;
vec3 place(vec2 uv){
  vec2 q=(uv-.5)*uSize; float t=dot(q,uBend.xy); vec3 p=vec3(q,-uBend.z*t*t);
  if(uPeelOn>.5){
    vec2 m=uPeel.xy,n=uPeel.zw; float s=dot(q-m,n);
    if(s>0.){ float a=min(s/uPeelR,2.75),r=s-a*uPeelR; float along=sin(a)*uPeelR+cos(a)*r, up=(1.-cos(a))*uPeelR+sin(a)*r; p.xy+=n*(along-s); p.z-=up; }
  }
  return p;
}
void main(){
  float e=.006; vec3 p=place(aUv),dx=place(aUv+vec2(e,0.))-place(aUv-vec2(e,0.)),dy=place(aUv+vec2(0.,e))-place(aUv-vec2(0.,e));
  mat4 mv=uView*uModel; vT=mat3(mv)*normalize(dx); vB=mat3(mv)*normalize(dy); vN=mat3(mv)*normalize(cross(dx,dy));
  vec4 w=mv*vec4(p,1.); vPos=w.xyz; vUv=aUv; vFold=uPeelOn>.5?dot((aUv-.5)*uSize-uPeel.xy,uPeel.zw):-9.; gl_Position=uProj*w;
}`;

// Foil differs per tier in pattern, scale and how fast it answers a tilt.
const CARD_FS = `#version 300 es
precision highp float;
in vec2 vUv; in vec3 vPos; in vec3 vN; in vec3 vT; in vec3 vB; in float vFold; out vec4 o;
uniform sampler2D uBg,uFrame,uSubject,uFront,uMask,uBack,uBackMask;
uniform float uTier,uHasSubject,uDim,uGlow,uAlpha,uHide; uniform vec3 uTint; uniform vec2 uTexel;
${STUDIO}
vec2 cell(vec2 p,out float id){ vec2 i=floor(p),f=fract(p),b=vec2(0.); float m=9.; id=0.;
  for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){ vec2 g=vec2(x,y),h=vec2(hash(i+g),hash(i+g+17.3)); vec2 r=g+h-f; float d=dot(r,r); if(d<m){m=d;b=r;id=hash(i+g+5.7);} } return b; }
void main(){
  vec2 q=(vUv-.5)*vec2(630.,880.); vec2 a=abs(q)-vec2(315.,440.)+26.; float sd=length(max(a,0.))+min(max(a.x,a.y),0.)-26.;
  float aa=max(fwidth(sd),.6); float cover=smoothstep(aa*.5,-aa*.5,sd); if(cover<.01) discard;
  vec3 N0=normalize(vN),E=normalize(-vPos); bool front=dot(N0,E)>0.; vec3 T=normalize(vT),B=normalize(vB);
  if(!front) N0=-N0;
  vec2 tilt=vec2(dot(E,T),dot(E,B)); vec3 col;
  if(!front||uHide>.5){
    vec2 uv=vec2(front?vUv.x:1.-vUv.x,vUv.y); vec3 c=texture(uBack,uv).rgb; vec3 m=texture(uBackMask,uv).rgb;
    float gx=texture(uBackMask,uv+vec2(uTexel.x,0.)).g-texture(uBackMask,uv-vec2(uTexel.x,0.)).g, gy=texture(uBackMask,uv+vec2(0.,uTexel.y)).g-texture(uBackMask,uv-vec2(0.,uTexel.y)).g;
    vec3 N=normalize(N0-T*gx*.8-B*gy*.8); vec3 env=studio(reflect(-E,N)); vec3 rb=spectrum(uv.x*1.1+uv.y*1.5+tilt.x*1.4+tilt.y*1.2);
    col=c*(.62+.46*max(dot(N,normalize(vec3(-.42,.62,.66))),0.))+env*.05+c*env*.12;
    col=mix(col,c*(.55+env*.85)+pow(luma(env),2.)*.12,m.b*.8)+rb*luma(env)*m.r*.42;
    if(vFold>-8.) col*=mix(.58,1.,smoothstep(.0,vFold<0.?.34:.13,abs(vFold)));          // the curl shades the flat part
    col+=uTint*uGlow*(.10+.9*smoothstep(-70.,0.,sd));
  }else{
    vec2 px=vec2(1.)/vec2(630.,880.);
    vec4 fr=texture(uFrame,vUv),ft=texture(uFront,vUv); vec3 m=texture(uMask,vUv).rgb;
    vec3 bg=texture(uBg,vUv-tilt*px*(uHasSubject>.5?26.:9.)).rgb;
    vec4 sj=uHasSubject>.5?texture(uSubject,vUv+tilt*px*22.):vec4(0.);
    vec4 sh=uHasSubject>.5?texture(uSubject,vUv+tilt*px*22.+vec2(-9.,13.)*px,3.):vec4(0.);
    float gx=texture(uMask,vUv+vec2(uTexel.x,0.)).g-texture(uMask,vUv-vec2(uTexel.x,0.)).g, gy=texture(uMask,vUv+vec2(0.,uTexel.y)).g-texture(uMask,vUv-vec2(0.,uTexel.y)).g;
    float body=sj.a*(1.-ft.a);
    vec2 g=vec2(gx,gy)*(1.-body*.86);
    float relief=uTier<2.5?.55:1.3; vec3 N=normalize(N0-T*g.x*relief-B*g.y*relief); vec3 R=reflect(-E,N); vec3 env=studio(R); float L=luma(env);
    vec3 envFlat=studio(reflect(-E,N0));
    vec3 c=bg; c*=1.-sh.a*(1.-sj.a)*.42; c=mix(c,fr.rgb/max(fr.a,.001),fr.a); c=mix(c,sj.rgb/max(sj.a,.001),sj.a); c=mix(c,ft.rgb/max(ft.a,.001),ft.a);
    vec3 inkc=c;
    float lit=.64+.46*max(dot(N,normalize(vec3(-.42,.62,.66))),0.);
    col=c*lit;
    // Holographic layer.
    float holo=m.r*(1.-body*.90)*(1.-ft.a*.65); vec3 rb=vec3(0.); float amt=0.; vec2 u=vUv*vec2(1.,1.397);
    float face=1.-smoothstep(.0,.9,length(tilt));
    if(uTier<.5){ }
    else if(uTier<1.5){ float band=smoothstep(.25,.0,abs(fract(u.x*.55+u.y*.8+tilt.x*1.5+tilt.y*1.2)-.5)); rb=mix(vec3(.85,.92,1.),spectrum(u.y+tilt.x),.25); amt=band*.34; }
    else if(uTier<2.5){ // tall beams that slide against the tilt
      float beam=noise(vec2(u.x*15.+tilt.x*9.,1.))*.65+noise(vec2(u.x*47.-tilt.x*14.,4.))*.35; beam=smoothstep(.36,.82,beam);
      rb=spectrum(u.y*1.15+u.x*.35+tilt.y*2.4+tilt.x*1.1); amt=beam*(.30+L*.85); }
    else if(uTier<3.5){ // broken glass
      float id; vec2 b=cell(u*vec2(9.,9.)+vec2(u.y*3.,0.),id); float hit=pow(max(0.,1.-abs(fract(id+dot(tilt,vec2(1.6,1.2))*1.3+dot(b,vec2(.35)))-.5)*2.4),2.2);
      rb=spectrum(id*.6+u.y*.9+tilt.x*1.9-tilt.y); amt=hit*(.42+L*.9)+.10*L; }
    else if(uTier<4.5){ // rays from the centre in warm foil
      vec2 c0=u-vec2(.5,.62); float an=atan(c0.y,c0.x),r=length(c0); float ray=noise(vec2(an*13.+tilt.x*5.,2.+tilt.y*3.)); ray=smoothstep(.42,.80,ray);
      rb=mix(spectrum(r*1.4-tilt.x*2.+an*.32),vec3(1.,.72,.34),.38); amt=ray*(.34+L*.95); }
    else { // star field with rings
      float id; vec2 b=cell(u*7.5,id); float r=length(b); float ring=smoothstep(.10,.0,abs(r-.12-.26*id))*step(.35,id); float dots=smoothstep(.13,.03,r);
      float on=.5+.5*sin(6.283*(id*3.+tilt.x*2.2+tilt.y*1.7)); rb=spectrum(u.x*.9+u.y*1.25+tilt.x*1.9+tilt.y*1.5+id*.25); amt=(ring*.8+dots*1.2)*on*(.35+L)+.22+L*.34; }
    vec3 dodge=col/max(1.-rb*.62*clamp(amt,0.,1.)*holo,.2);
    col=mix(col,dodge,.72)+rb*amt*holo*.20;
    // Glitter in the top tiers.
    if(uTier>2.5){ vec2 gp=vUv*vec2(630.,880.)*.36; float gh=hash(floor(gp)); float tw=pow(max(0.,1.-abs(fract(gh*7.+tilt.x*3.3+tilt.y*2.7)-.5)*5.),3.); col+=rb*step(.955,gh)*tw*holo*(.8+L)*.9; }
    // Metal leaf takes its colour from the print.
    float leaf=m.b*(1.-body); vec3 metal=inkc*(.56+env*.92)+pow(L,2.)*.16; metal=mix(metal,metal*(.72+.55*spectrum(u.x+u.y+tilt.x*1.7)),uTier>4.5?.30:.08); col=mix(col,metal,leaf);
    // Clear coat, none on matte paper.
    float fres=pow(1.-max(dot(N0,E),0.),4.); float coat=uTier<.5?.012:.040; col+=envFlat*(coat+fres*.30);
    col+=uTint*uGlow*smoothstep(-34.,0.,sd)*.9;
  }
  float rim=smoothstep(-3.4,-1.,sd); col=mix(col,vec3(.86,.84,.80)*(.45+.5*luma(studio(reflect(-E,N0)))),rim*.35);
  col*=uDim; col=col/(1.+max(col-.88,0.)*.8);
  o=vec4(col*cover,cover)*uAlpha;
}`;

const FLAT_VS = `#version 300 es
precision highp float;
layout(location=0) in vec2 aUv; uniform mat4 uModel,uView,uProj; uniform vec2 uSize; out vec2 vUv; out vec3 vPos; out vec3 vN;
void main(){ mat4 mv=uView*uModel; vec4 w=mv*vec4((aUv-.5)*uSize,0.,1.); vPos=w.xyz; vN=mat3(mv)*vec3(0.,0.,1.); vUv=aUv; gl_Position=uProj*w; }`;

// kind 0: play mat, 1: soft shadow, 2: printed board
const FLAT_FS = `#version 300 es
precision highp float;
in vec2 vUv; in vec3 vPos; in vec3 vN; out vec4 o; uniform float uKind,uSoft,uAlpha,uDim; uniform vec2 uSize; uniform vec4 uRect; uniform vec3 uTint; uniform float uGlow; uniform sampler2D uPrint;
${STUDIO}
void main(){
  if(uKind<.5){
    vec2 p=(vUv-.5)*uSize; float weave=noise(p*vec2(62.,60.))*.5+noise(p*130.)*.5; float cloud=fbm(p*.55);
    float r=length(p-vec2(-.5,.8)); vec3 base=mix(vec3(.205,.196,.190),vec3(.058,.055,.057),smoothstep(.3,8.,r));
    vec4 pr=texture(uPrint,clamp(p/vec2(11.,7.4)+.5,0.,1.)); base=mix(base,base*1.9+vec3(.016),pr.a*.55);
    vec3 col=base*(.80+.28*weave+.18*(cloud-.5)); col+=uTint*uGlow*exp(-dot(p,p)*.10)*.34;
    col=mix(col,vec3(.030,.029,.031),smoothstep(5.5,12.,p.y)); col*=uDim; o=vec4(col,1.); return;
  }
  if(uKind<1.5){
    vec2 p=(vUv-.5)*uSize; vec2 a=abs(p)-uRect.xy; float d=length(max(a,0.))+min(max(a.x,a.y),0.);
    float s=1.-smoothstep(-uSoft,uSoft,d); o=vec4(0.,0.,0.,s*s*uAlpha); return;
  }
  vec4 pr=texture(uPrint,uRect.xy+vUv*uRect.zw); vec3 N=normalize(vN),E=normalize(-vPos); if(dot(N,E)<0.) N=-N;
  vec3 env=studio(reflect(-E,N)); float grain=noise(vUv*uSize*90.)*.05;
  vec3 col=pr.rgb*(.66+.44*max(dot(N,normalize(vec3(-.42,.62,.66))),0.)-grain)+env*.045; col+=uTint*uGlow; col*=uDim; o=vec4(col*pr.a,pr.a)*uAlpha;
}`;

// Light effects: additive quads that face the camera, drawn in one instanced call.
const FX_VS = `#version 300 es
precision highp float;
layout(location=0) in vec2 aUv; layout(location=1) in vec4 aPos; layout(location=2) in vec4 aColor; layout(location=3) in vec4 aData;
uniform mat4 uProj; out vec2 vUv; out vec4 vColor; out vec4 vData;
void main(){ vec2 q=(aUv-.5)*vec2(aPos.w,aPos.w*aData.y); float c=cos(aData.x),s=sin(aData.x); vUv=aUv*2.-1.; vColor=aColor; vData=aData; gl_Position=uProj*vec4(aPos.xyz+vec3(q.x*c-q.y*s,q.x*s+q.y*c,0.),1.); }`;
const FX_FS = `#version 300 es
precision highp float;
in vec2 vUv; in vec4 vColor; in vec4 vData; out vec4 o; ${STUDIO}
void main(){ float r=length(vUv),k=vData.z,a;
  if(k<.5) a=pow(max(0.,1.-r),2.4);                                              // glow
  else if(k<1.5){ float an=atan(vUv.y,vUv.x); float n=noise(vec2(an*5.+vData.w,vData.w*1.3))*.6+noise(vec2(an*17.-vData.w*2.,3.))*.4; a=smoothstep(.36,.86,n)*pow(max(0.,1.-r),1.5)*smoothstep(.04,.22,r); } // rays
  else if(k<2.5) a=smoothstep(.10,.0,abs(r-.86))*.9+smoothstep(.34,.0,abs(r-.86))*.22;   // ring
  else if(k<3.5) a=max(0.,1.-abs(vUv.x))*pow(max(0.,1.-abs(vUv.y)),1.6);           // streak
  else { vec2 p=abs(vUv); a=max(0.,1.-p.x*p.y*60.)*pow(max(0.,1.-r),2.); }        // four-point star
  o=vec4(vColor.rgb*a*vColor.a,0.); }`;

// ---------------------------------------------------------------- renderer

class Renderer {
  constructor(canvas) {
    const gl = canvas.getContext('webgl2', { antialias: true, alpha: false, powerPreference: 'high-performance' });
    if (!gl) throw new Error('WebGL2 unavailable');
    this.gl = gl; this.canvas = canvas;
    this.pack = this.program(PACK_VS, PACK_FS); this.card = this.program(CARD_VS, CARD_FS);
    this.flat = this.program(FLAT_VS, FLAT_FS); this.fx = this.program(FX_VS, FX_FS);
    this.grids = { pack: this.grid(56, 84), card: this.grid(36, 50), quad: this.grid(1, 1) };
    this.packFar = this.grid(14, 20);
    this.fxData = new Float32Array(12 * 420); this.fxCount = 0;
    this.fxVao = gl.createVertexArray(); gl.bindVertexArray(this.fxVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.grids.quad.vb); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.grids.quad.ib);
    this.fxBuffer = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, this.fxBuffer); gl.bufferData(gl.ARRAY_BUFFER, this.fxData.byteLength, gl.DYNAMIC_DRAW);
    for (let i = 0; i < 3; i++) { gl.enableVertexAttribArray(i + 1); gl.vertexAttribPointer(i + 1, 4, gl.FLOAT, false, 48, i * 16); gl.vertexAttribDivisor(i + 1, 1); }
    gl.bindVertexArray(null);
    this.aniso = gl.getExtension('EXT_texture_filter_anisotropic');
    this.blank = this.texture(Object.assign(document.createElement('canvas'), { width: 1, height: 1 }));
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); gl.depthFunc(gl.LEQUAL);
  }
  program(vs, fs) {
    const gl = this.gl, p = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
      gl.attachShader(p, s);
    }
    gl.linkProgram(p); if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
    const u = {}, n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); let unit = 0;
    gl.useProgram(p);
    for (let i = 0; i < n; i++) {
      const info = gl.getActiveUniform(p, i), name = info.name.replace('[0]', ''), at = gl.getUniformLocation(p, info.name);
      if (info.type === gl.SAMPLER_2D) { const slot = unit++; gl.uniform1i(at, slot); u[name] = t => { gl.activeTexture(gl.TEXTURE0 + slot); gl.bindTexture(gl.TEXTURE_2D, t || this.blank); }; }
      else if (info.type === gl.FLOAT) u[name] = info.size > 1 ? v => gl.uniform1fv(at, v) : v => gl.uniform1f(at, v);
      else if (info.type === gl.FLOAT_VEC2) u[name] = v => gl.uniform2fv(at, v);
      else if (info.type === gl.FLOAT_VEC3) u[name] = v => gl.uniform3fv(at, v);
      else if (info.type === gl.FLOAT_VEC4) u[name] = v => gl.uniform4fv(at, v);
      else u[name] = v => gl.uniformMatrix4fv(at, false, v);
    }
    return { p, u };
  }
  grid(nx, ny) {
    const gl = this.gl, v = [], ix = [];
    for (let y = 0; y <= ny; y++) for (let x = 0; x <= nx; x++) v.push(x / nx, y / ny);
    for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++) { const a = y * (nx + 1) + x, b = a + nx + 1; ix.push(a, a + 1, b, b, a + 1, b + 1); }
    const vao = gl.createVertexArray(), vb = gl.createBuffer(), ib = gl.createBuffer();
    gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, vb); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(v), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(ix), gl.STATIC_DRAW); gl.bindVertexArray(null);
    return { vao, vb, ib, n: ix.length };
  }
  // `straight` keeps colour under alpha 0, which the pack print uses as a material flag.
  texture(source, { straight = false, repeat = false } = {}) {
    const gl = this.gl, t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true); gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, !straight);
    if (source.data && source.width) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, source.width, source.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, source.data);
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, repeat ? gl.REPEAT : gl.CLAMP_TO_EDGE);
    if (this.aniso) gl.texParameterf(gl.TEXTURE_2D, this.aniso.TEXTURE_MAX_ANISOTROPY_EXT, 8);
    return t;
  }
  use(prog, mesh, values) {
    const gl = this.gl; if (this.now !== prog) { gl.useProgram(prog.p); this.now = prog; }
    prog.u.uView?.(this.view); prog.u.uProj?.(this.proj);
    for (const k in values) prog.u[k]?.(values[k]);
    gl.bindVertexArray(mesh.vao); gl.drawElements(gl.TRIANGLES, mesh.n, gl.UNSIGNED_SHORT, 0);
  }
  begin(view, proj) {
    const gl = this.gl; this.view = view; this.proj = proj; this.fxCount = 0; this.now = null;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height); gl.clearColor(.03, .029, .031, 1); gl.depthMask(true); gl.enable(gl.DEPTH_TEST); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }
  depth(test, write) { const gl = this.gl; test ? gl.enable(gl.DEPTH_TEST) : gl.disable(gl.DEPTH_TEST); gl.depthMask(write); }
  // kind: 0 glow, 1 rays, 2 ring, 3 streak, 4 star. Position is in view space.
  light(kind, p, size, color, alpha, angle = 0, stretch = 1, seed = 0) {
    if (this.fxCount >= 420 || alpha <= .002) return;
    this.fxData.set([p[0], p[1], p[2], size, color[0], color[1], color[2], alpha, angle, stretch, kind, seed], this.fxCount++ * 12);
  }
  flushLights(test = false) {
    const gl = this.gl; if (!this.fxCount) return;
    this.depth(test, false); gl.useProgram(this.fx.p); this.now = null; this.fx.u.uProj(this.proj);
    gl.blendFunc(gl.ONE, gl.ONE); gl.bindVertexArray(this.fxVao); gl.bindBuffer(gl.ARRAY_BUFFER, this.fxBuffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.fxData.subarray(0, this.fxCount * 12));
    gl.drawElementsInstanced(gl.TRIANGLES, this.grids.quad.n, gl.UNSIGNED_SHORT, 0, this.fxCount);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); this.fxCount = 0; this.depth(true, true);
  }
}

// Wrinkles of a sealed foil pack: normal in rg, occlusion in alpha.
function foilTexture(w = 384, h = 720) {
  const height = new Float32Array(w * h); let seed = 7;
  const rnd = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
  const lattice = new Float32Array(4096).map(() => rnd());
  const noise = (x, y) => { const X = Math.floor(x), Y = Math.floor(y), fx = x - X, fy = y - Y, s = t => t * t * (3 - 2 * t), at = (a, b) => lattice[((a & 63) * 64 + (b & 63))]; const a = at(X, Y), b = at(X + 1, Y), c = at(X, Y + 1), d = at(X + 1, Y + 1), u = s(fx), v = s(fy); return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v; };
  // Tucks fan out of the seals; longer folds cross the face.
  const tucks = Array.from({ length: 34 }, (_, i) => ({ top: i % 2, x: rnd(), lean: (rnd() - .5) * .9, len: .07 + rnd() * rnd() * .34, width: .006 + rnd() * .016, k: (.35 + rnd() * .8) * (rnd() < .5 ? -1 : 1) }));
  const folds = Array.from({ length: 11 }, () => { const a = (rnd() - .5) * 2.4 + (rnd() < .5 ? Math.PI / 2 : 0); return { x: rnd(), y: .1 + rnd() * .8, dx: Math.cos(a), dy: Math.sin(a), len: .10 + rnd() * .26, width: .008 + rnd() * .013, k: (.3 + rnd() * .5) * (rnd() < .5 ? -1 : 1) }; });
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
    const x = i / w, y = j / h, Y = y * 1.875; let z = (noise(x * 4 + 3, Y * 4) - .5) * 1.0 + (noise(x * 11, Y * 9 + 5) - .5) * .34;
    for (const t of tucks) { const d = t.top ? 1 - .047 - y : y - .047; if (d < 0 || d > t.len) continue; const c = t.x + t.lean * d, e = (x - c) / (t.width * (1 + d / t.len * 2.4)); if (Math.abs(e) < 3) z += t.k * Math.exp(-e * e) * (1 - d / t.len) * .62; }
    for (const f of folds) { const ax = x - f.x, ay = (y - f.y) * 1.875, s = ax * f.dx + ay * f.dy, e = (ax * f.dy - ay * f.dx + Math.sin(s * 30) * .004) / f.width, g = Math.abs(s) / f.len; if (g < 1 && Math.abs(e) < 3) z += f.k * Math.exp(-Math.abs(e) * 1.4) * (1 - g) * .42; }
    height[j * w + i] = z;
  }
  const data = new Uint8Array(w * h * 4);
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) {
    const at = (a, b) => height[Math.min(h - 1, Math.max(0, b)) * w + Math.min(w - 1, Math.max(0, a))];
    const dx = (at(i + 1, j) - at(i - 1, j)) * w * .0145, dy = (at(i, j + 1) - at(i, j - 1)) * w * .0145, k = (j * w + i) * 4;
    const hollow = (at(i - 5, j) + at(i + 5, j) + at(i, j - 5) + at(i, j + 5)) / 4 - at(i, j);
    data[k] = 127.5 - Math.max(-1, Math.min(1, dx)) * 127; data[k + 1] = 127.5 - Math.max(-1, Math.min(1, dy)) * 127; data[k + 2] = 128; data[k + 3] = 255 * Math.max(.62, Math.min(1, .93 - hollow * .9));
  }
  return { data, width: w, height: h };
}
