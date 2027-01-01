/* ---------- drawing the world ---------- */
const stage = $('stage'), glc = $('gl'), ink = $('ink'), pen = ink.getContext('2d');
const gl = glc.getContext('webgl2', {antialias: false, alpha: false});
/* How much of the screen's resolution is used; a slow graphics card gets by with less. */
let sharp = 1, laggard = 0;
let field, hides, hairs, organs, dpr = 1, vw = 1, vh = 1;
const cam = {x: W / 2, y: H / 2, s: 9, tx: W / 2, ty: H / 2, ts: 9, follow: true};

const SUN = `float sun(float x){ return .5-.5*cos(6.28318*(day+x/${W}.)); }`;
const FIELD_FRAG = `#version 300 es
precision highp float;
uniform vec2 cam, half_; uniform float scale, day, dark, clock;
uniform vec3 slide, alga, rot, mat_, rock, deep, warm; uniform sampler2D ground, water, coat; uniform vec2 grain[6];
out vec4 o;
${SUN}
vec3 hash(vec2 p){ vec3 q=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973)); q+=dot(q,q.yxz+33.33); return fract((q.xxy+q.yzz)*q.zyx); }
/* Smooth noise that fits round the world. */
float noise(vec2 p, vec2 size){ vec2 i=floor(p), f=p-i; f=f*f*(3.-2.*f); return mix(mix(hash(mod(i,size)).x,hash(mod(i+vec2(1,0),size)).x,f.x),mix(hash(mod(i+vec2(0,1),size)).x,hash(mod(i+1.,size)).x,f.x),f.y); }
void main(){
  vec2 at=(gl_FragCoord.xy-half_)/scale, w=cam+at;
  const vec2 size=vec2(${W}.,${H}.);
  vec4 n=texture(ground,w/size), q=texture(water,w/size);
  bool night=dark>.5;
  /* Water: deeper is darker, warm water glows. */
  vec3 c=mix(slide,deep,smoothstep(.25,.95,q.r)*.85);
  c=mix(c,warm,smoothstep(.5,.95,q.g)*(night?.55:.5));
  c=mix(c,mix(c,alga,night?.34:.36),smoothstep(0.,.9,n.r));
  c=mix(c,mix(c,mat_,.34),smoothstep(.1,.9,n.b));
  /* Light that the surface gathers wanders over the shallows. */
  vec2 wander=w+2.2*vec2(noise(w*.5+vec2(0,clock*.13),size*.5),noise(w*.5+vec2(clock*.11,31.),size*.5));
  float lens=1.-abs(2.*noise(wander*.5+vec2(clock*.10,0),size*.5)-1.), lens2=1.-abs(2.*noise(wander.yx*.5-vec2(clock*.08,3.),size.yx*.5)-1.);
  c+=(night?vec3(.16,.13,.22):vec3(.10))*pow(lens*lens2,3.)*smoothstep(.75,.15,q.r);
  /* Food as grains, one of each kind per half unit, swaying a little. */
  const float g=.5;
  vec2 cell=floor(w/g);
  float a1=0., a2=0., a3=0., core=0.;
  /* Everything that grows on one kind of ground runs along one grain: the grip that opens it. */
  for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){
    vec2 k=cell+vec2(x,y);
    vec3 h=hash(mod(k,size/g));
    vec2 p=(k+.5+(h.xy-.5)*.7)*g;
    vec4 have=texture(ground,p/size);
    vec2 v=grain[int(texture(coat,p/size).r*255.+.5)%6], b=vec2(dot(w-p,v),v.x*(w-p).y-v.y*(w-p).x);
    float sway=.20*sin(clock*1.3+p.x*.8+p.y*.5+h.z*2.); b=vec2(b.x-sway*b.y,b.y+sway*b.x);
    float r=g*.62*sqrt(max(0.,have.r-.18*h.z))*mix(.55,1.,h.z);
    float d=length(b*vec2(.62,1.5)), a=clamp((r-d)*scale+.5,0.,1.)*step(.02,r);
    a1=max(a1,a*mix(.45,.95,h.z));
    core=max(core,a*smoothstep(.75,.35,d/max(r,.001))*step(6.,r*scale));
    /* Detritus: slivers lying roughly along the grain. */
    vec2 e=b-(h.yz-.5)*.3; float t=(h.x-.5)*.9; e=vec2(e.x*cos(t)+e.y*sin(t),e.y*cos(t)-e.x*sin(t));
    float z=g*.6*sqrt(max(0.,have.g-.05-.25*h.y));
    a2=max(a2,clamp((z-length(e*vec2(.75,2.4)))*scale+.5,0.,1.)*step(.02,z)*.8);
    /* Mats: filaments combed along it. */
    vec2 f=b; float m=sqrt(max(0.,have.b-.1*h.x));
    a3=max(a3,clamp((.085*m-abs(f.y+.12*sin(f.x*3.+h.z*6.)))*scale+.5,0.,1.)*clamp((.75*m*g*1.6-abs(f.x))*scale+.5,0.,1.)*step(.1,m));
  }
  vec3 leaf=night?alga*.86:alga;
  c=mix(c,leaf,a1*.6);
  c=mix(c,night?leaf*1.15:leaf*.72,core*.5);
  c=mix(c,mat_,a3*.8);
  c=mix(c,rot,a2*.85);
  /* Rock: a low wall, lit from the same side as the living, with its shadow beside it. */
  float edge=(n.a-.5)*10., inside=clamp((.45-edge)*scale+.5,0.,1.), shade=(texture(ground,(w+vec2(-.45,.6))/size).a-.5)*10.;
  c*=1.-(night?.5:.26)*smoothstep(1.,-.2,shade)*(1.-inside);
  if(inside>0.){
    vec2 e=vec2(.5,0);
    vec2 up=vec2(texture(ground,(w+e.xy)/size).a-texture(ground,(w-e.xy)/size).a,texture(ground,(w+e.yx)/size).a-texture(ground,(w-e.yx)/size).a)*10.*smoothstep(-1.3,.5,edge);
    vec2 f=vec2(.09,0), b=w+.9*vec2(noise(w,size),noise(w+41.,size)); float m=0.; vec2 rough=vec2(0);
    for(int k=0;k<2;k++){ float z=k==0?1.5:5., a=k==0?1.:.4; if(z*3.>scale) break; float here=noise(b*z,size*z); m+=a*here; rough+=a*vec2(noise((b+f.xy)*z,size*z)-here,noise((b+f.yx)*z,size*z)-here)*(k==0?4.:1.3); }
    vec3 nn=normalize(vec3(up*.95-rough,1.)); float lit=.5+.5*dot(nn,vec3(-.49,.66,.57));
    vec3 stone=rock*mix(night?.34:.62,night?1.5:1.16,lit)*mix(.88,1.08,m); stone=mix(stone,alga*lit,.20*smoothstep(.62,.95,noise(w*.9+9.,size*.9))*smoothstep(.95,.4,q.r));
    c=mix(c,stone,inside);
  }
  /* Daylight goes round. */
  float light=sun(w.x);
  c*=mix(night?vec3(.60,.60,.80):vec3(.83,.79,.92),vec3(1),light);
  c*=1.-(night?.16:.06)*smoothstep(.55,1.15,length((gl_FragCoord.xy-half_)/half_)*.8);
  o=vec4(c,1);
}`;

const LCH = `vec3 lch(float L,float C,float turn){
  float h=turn*6.28318, a=C*cos(h), b=C*sin(h);
  vec3 m=vec3(L+.3963377774*a+.2158037573*b,L-.1055613458*a-.0638541728*b,L-.0894841775*a-1.2914855480*b); m=m*m*m;
  vec3 r=mat3(4.0767416621,-1.2684380046,-.0041960863,-3.3077115913,2.6097574011,-.7034186147,.2309699292,-.3413193965,1.7076147010)*m;
  r=clamp(r,0.,1.); return mix(12.92*r,1.055*pow(r,vec3(1./2.4))-.055,step(.0031308,r));
}
`;
/* Skins. Every body in view has one tile of an atlas that says how deep each point lies under its
   surface, and a mesh that bends. Light is worked out from the depth, as if the body were a drop. */
const TILE = 128, TILES = 16, ROWS = 320, ROW = 24;
const SKIN_VERT = `#version 300 es
precision highp float; precision highp int;
in vec2 at, uv, turn; in float row;
uniform vec2 cam, half_; uniform float scale, day; uniform highp sampler2D info;
flat out vec4 v0, v1, v2, v3, v4, v5; out vec2 q, dir; out float light;
${SUN}
void main(){
  int r=int(row);
  v0=texelFetch(info,ivec2(0,r),0); v1=texelFetch(info,ivec2(1,r),0); v2=texelFetch(info,ivec2(2,r),0); v3=texelFetch(info,ivec2(3,r),0); v4=texelFetch(info,ivec2(4,r),0); v5=texelFetch(info,ivec2(5,r),0);
  q=uv; dir=turn; light=sun(at.x);
  gl_Position=vec4((at-cam)*scale/half_,v3.w,1);
}`;
const SKIN_FRAG = `#version 300 es
precision highp float;
/* v0: colour, stripe colour, stripes, leaf. v1: shell, hurt, vigour, falling apart. v2: reach, arms, a number of its own, plainness.
   v3: where its picture starts, distance between points, depth in the heap. v4: size of the picture, its tile.
   v5: a line around it: strength, distance, width. */
flat in vec4 v0, v1, v2, v3, v4, v5; in vec2 q, dir; in float light;
uniform highp sampler2D skins; uniform float scale, dark, clock, under; uniform vec3 alga, ink;
out vec4 o;
${LCH}
vec2 rnd(vec2 p){ vec3 k=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973)); k+=dot(k,k.yzx+33.33); return fract((k.xx+k.yz)*k.zy); }
float deep(vec2 t){ return texture(skins,(clamp(t,vec2(0),v4.xy-1.)+v4.zw+.5)/${TILE * TILES}.).r; }
/* Smooth between the points, for bodies seen from close by. */
float soft(vec2 t){
  vec2 i=floor(t), f=t-i, g=1.-f;
  vec2 w0=g*g*g/6., w1=(4.-6.*f*f+3.*f*f*f)/6., w3=f*f*f/6., w2=1.-w0-w1-w3;
  vec2 a=w0+w1, b=w2+w3, h=i-1.+w1/a, k=i+1.+w3/b;
  return a.y*(a.x*deep(h)+b.x*deep(vec2(k.x,h.y)))+b.y*(a.x*deep(vec2(h.x,k.y))+b.x*deep(k));
}
/* Grains in the plasm: how much of one there is at a point. */
float grains(vec2 p, float size, float many){
  vec2 c=floor(p/size); float m=0.;
  for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){ vec2 k=c+vec2(x,y), h=rnd(k+v2.z); if(h.x*.97>many) continue; float r=mix(.2,.46,h.y), d=length(p/size-k-.5-(rnd(k+7.3)-.5)*.7); m=max(m,smoothstep(r,r*.45,d)); }
  return m;
}
void main(){
  vec2 t=(q-v3.xy)/v3.z; bool night=dark>.5, near_=scale*v3.z>1.6;
  vec2 to=vec2(dir.x,-dir.y);
  if(under>.5){
    /* The shadow falls away from the light; at night the body lights the water around it. */
    vec2 w=vec2(-.28,.42), fall=vec2(w.x*to.x-w.y*to.y,w.x*to.y+w.y*to.x);
    float s=deep(t), b=deep(t+fall/v3.z), alive=1.-v1.w;
    float shade=smoothstep(-.3,.45,b)*(night?.5:.34)*alive;
    float halo=night?exp(min(0.,s)*3.2)*smoothstep(-.88,-.3,s)*.2*alive*mix(.4,1.,v1.z):0.;
    o=vec4(lch(.7,.13*(1.-.85*v2.w),(25.+360.*v0.x)/360.)*halo*mix(.75,1.,light)+(night?vec3(0):vec3(.16,.06,.2)*shade),shade);
    float line=v5.x*clamp((v5.z-abs(s+v5.y))*scale+.5,0.,1.); o=o*(1.-line)+vec4(ink*line,line); return;
  }
  float s=near_?soft(t):deep(t), e1=near_?1.:.8;
  vec2 g=near_?vec2(soft(t+vec2(e1,0))-soft(t-vec2(e1,0)),soft(t+vec2(0,e1))-soft(t-vec2(0,e1))):vec2(deep(t+vec2(e1,0))-deep(t-vec2(e1,0)),deep(t+vec2(0,e1))-deep(t-vec2(0,e1)));
  g/=2.*e1*v3.z;
  vec2 rest=q;
  /* The dead come apart from the edges. */
  if(v1.w>0.){ float m=grains(rest,.42,1.)*.6+grains(rest+3.,.9,1.)*.5; s-=v1.w*(.25+1.5*m)*min(1.2,.35+.3*v2.x); }
  float a=clamp(s*scale+.5,0.,1.);
  if(a<=.01) discard;
  float turn=(25.+360.*v0.x)/360., C=(1.-.85*v2.w)*mix(.4,1.,v1.z)*(1.-.75*v1.w);
  float R=clamp(.42*v2.x,.42,1.15), e=clamp(s/R,0.,1.), steep=1.-e;
  vec2 out_=-vec2(g.x*dir.x-g.y*dir.y,g.x*dir.y+g.y*dir.x);
  /* Armour is made of scales, each a little drop of its own. */
  vec2 bump=vec2(0);
  float plate=smoothstep(.25,.9,v1.x);
  if(plate>0.&&scale>9.){ vec2 c=rest/.44, k=floor(c); float b1=9.,b2=9.; vec2 at1=vec2(0); for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){ vec2 h=k+vec2(x,y)+.5+(rnd(k+vec2(x,y)+v2.z)-.5)*.6-c; float d=dot(h,h); if(d<b1){ b2=b1; b1=d; at1=h; } else b2=min(b2,d); } bump=-at1*plate*.8; bump=vec2(bump.x*dir.x-bump.y*dir.y,bump.x*dir.y+bump.y*dir.x); steep=max(steep,plate*.5*smoothstep(.10,.0,sqrt(b2)-sqrt(b1))); }
  vec3 n=vec3(out_*steep+bump*.55,0); n.z=sqrt(max(.02,1.-dot(n.xy,n.xy)));
  const vec3 L=vec3(-.49,.66,.57);
  float lit=.5+.5*dot(n,L), rim=pow(steep,2.4), through=pow(max(0.,-dot(n.xy,L.xy)),1.6);
  /* Flesh, its stripes and its grains, which stream round under the membrane. */
  float stripe=0.;
  if(v0.z>.5){ float u=v2.y<3.?(rest.x+v2.x)/(2.*v2.x):length(rest)/v2.x; u+=.012*sin(rest.y*5.+rest.x*2.); float w=sin(6.28318*u*v0.z), f=clamp(6.28318*v0.z/(2.*v2.x*scale)*1.5,.15,1.); stripe=smoothstep(-f,f,-w); }
  float hueTurn=mix(turn,(25.+360.*v0.y)/360.,step(.5,stripe)), deepen=mix(1.,1.45,abs(stripe-.5)*2.*step(.5,stripe));
  vec3 flesh=night?lch(mix(.31,.47,lit)*mix(.9,1.,v1.z)+.05*stripe,.105*C*deepen,hueTurn):lch(mix(.74,.95,lit)-.07*stripe,.085*C*deepen,hueTurn);
  vec3 bright=night?lch(.88,.09*C,turn):lch(.45,.14*C,turn);
  float grain=0., leafy=0.;
  if(scale>7.){
    vec2 flow=vec2(-g.y,g.x)*smoothstep(.0,.5,s)*.9+.12*vec2(sin(rest.y*1.7+v2.z),cos(rest.x*1.3)); float show=smoothstep(7.,16.,scale);
    for(int k=0;k<2;k++){ float f=fract(clock*.11+v2.z+.5*float(k)), w=1.-abs(2.*f-1.); vec2 p=rest-flow*(f-.5)*2.6;
      grain+=w*grains(p,.17,.55)*show;
      if(v0.w>.03) leafy+=w*grains(p+5.,.34,clamp(.25+v0.w,0.,1.))*show; }
  } else leafy=.5*v0.w;
  float inside=smoothstep(.04,.22,s);
  flesh=mix(flesh,flesh*(night?1.5:.86),grain*inside*.5);
  flesh=mix(flesh,(night?alga*.95:alga*.92)*mix(.7,1.12,lit),clamp(leafy*(1.-stripe*.6),0.,1.)*inside*.85*(1.-v1.w));
  vec3 c=flesh+(night?lch(.55,.14*C,turn)*through*.55:vec3(0));
  if(!night) c=mix(c,lch(.97,.05*C,turn),through*.55);
  c=mix(c,bright,clamp(rim*(night?.62:.5),0.,1.));
  /* The membrane itself. */
  float tight=max(1.3/scale,.045+.10*v1.x), line=1.-smoothstep(tight*.55,tight*1.25,s);
  c=mix(c,bright*(night?1.-.35*v1.x:1.-.45*v1.x),line*.85);
  /* Wet: one window of light, and a soft one under it. */
  vec3 h=normalize(L+vec3(0,0,1)); float wet=max(0.,dot(normalize(vec3(out_*min(1.,steep*1.15)+bump*.5,sqrt(max(.05,1.-steep*steep*dot(out_,out_))))),h));
  c+=(pow(wet,70.)*.75+pow(wet,14.)*.10)*(1.-v1.w)*mix(.5,1.,v1.z)*(night?vec3(1,.97,.93):vec3(1));
  c=mix(c,night?vec3(1.,.22,.25):vec3(.86,.05,.10),v1.y*(.25+.6*max(rim,line)));
  c*=mix(night?.74:.95,1.,light);
  a*=mix(night?.84:.88,1.,clamp(rim+line+plate*.5,0.,1.))*(1.-v1.w*v1.w);
  o=vec4(c*a,a);
}`;
/* Hairs, feet, spines, jaws, tails and cords: a strip that tapers, curls and carries a wave. */
const SEGMENTS = 12;
const HAIR_VERT = `#version 300 es
precision highp float;
in vec2 corner; in vec4 base, form, wave, look;
uniform vec2 cam, half_; uniform float scale, day;
out vec2 uv; flat out vec4 v; flat out float light; out float wide, half_w;
${SUN}
void main(){
  float e=corner.x, L=base.w, w=base.z+form.z*e; vec2 p;
  if(abs(form.z)<.02) p=L*e*vec2(cos(base.z),sin(base.z)); else p=L/form.z*vec2(sin(w)-sin(base.z),cos(base.z)-cos(w));
  vec2 n=vec2(-sin(w),cos(w));
  p+=n*wave.x*pow(e,.8)*sin(wave.y-wave.z*e);
  float r=mix(form.x,form.y,pow(e,.8)), least=.7/scale; wide=min(1.,r/least); r=max(r,least)+.6/scale;
  uv=vec2(e,corner.y*r*scale); v=look; half_w=r*scale-.6; light=sun(base.x);
  gl_Position=vec4((base.xy+p+n*corner.y*r-cam)*scale/half_,wave.w,1);
}`;
const HAIR_FRAG = `#version 300 es
precision highp float;
in vec2 uv; flat in vec4 v; flat in float light; in float wide, half_w; uniform float dark; out vec4 o;
${LCH}
void main(){
  /* v: colour, hurt or how hard it is, plainness */
  float C=1.-.85*v.z, turn=(25.+360.*v.x)/360., hard=max(0.,-v.y), a=clamp(half_w-abs(uv.y)+.5,0.,1.)*wide; bool night=dark>.5;
  float round_=1.-pow(min(1.,abs(uv.y)/max(half_w,1.)),2.);
  vec3 c=night?lch(mix(.62,.86,round_),.10*C,turn):lch(mix(.40,.60,round_),.13*C,turn);
  c=mix(c,night?vec3(1.,.95,.88)*mix(.7,1.,round_):lch(mix(.24,.42,round_),.06,turn),hard);
  c=mix(c,vec3(.95,.15,.2),max(0.,v.y)*.7);
  c*=mix(night?.74:.95,1.,light);
  a*=mix(1.,.55,uv.x*(1.-hard)); o=vec4(c*a,a);
}`;
const ORGAN_VERT = `#version 300 es
precision highp float;
in vec2 corner; in vec4 place, look, more;
uniform vec2 cam, half_; uniform float scale, day;
out vec2 uv; out float rpx; flat out vec4 v, m; flat out float kind, light;
${SUN}
void main(){
  light=sun(place.x);
  kind=place.w; v=look; m=more; rpx=place.z*scale; uv=corner*(1.+1.5/max(rpx,.5));
  gl_Position=vec4((place.xy-cam+uv*place.z)*scale/half_,more.x,1);
}`;
const ORGAN_FRAG = `#version 300 es
precision highp float;
in vec2 uv; in float rpx; flat in vec4 v, m; flat in float kind, light;
uniform float dark; uniform vec3 lit;
out vec4 o;
${LCH}
void main(){
  /* v: place on the wheel, belief or gape, value, plainness (dice rollers are unstained). m: depth in the heap, strength, two angles or amounts */
  float d=length(uv), a=clamp((1.-d)*rpx+.5,0.,1.), turn=(25.+360.*v.x)/360., C=1.-.85*v.w, add=1.;
  bool night=dark>.5; vec3 c;
  float ball=.5+.5*dot(vec3(uv,sqrt(max(0.,1.-d*d))),vec3(-.49,.66,.57)), gleam=smoothstep(.34,.12,length(uv-vec2(-.33,.42)));
  if(kind<2.5){
    /* A state of its model: a vesicle with a nucleus. */
    float good=v.z*.5+.5, open=m.z;
    vec3 body=night?lch(mix(.27,.80,good),.10*C,turn):lch(mix(.58,.985,good),mix(.12,.018,good)*C,turn);
    vec3 wall=night?lch(mix(.44,.92,good),.09*C,turn):lch(mix(.42,.66,good),.13*C,turn);
    float edge=clamp((d-1.)*rpx+max(1.,rpx*.07)+.5,0.,1.);
    c=mix(body*mix(mix(.78,1.12,ball),1.,open),wall,edge*smoothstep(1.5,4.,rpx)*.85);
    float nr=mix(.30,.46,v.y), n=clamp((nr-d)*rpx+.5,0.,1.);
    c=mix(c,mix(wall,lit,smoothstep(.02,.35,v.y)),n*smoothstep(1.5,5.,rpx)*mix(.75,1.,v.y));
    a*=mix(mix(.72,1.,smoothstep(.5,1.,d)),1.,open);
  }
  else if(kind<3.5){
    /* A context in force is a ring around its cells; the others are granules in the plasm. */
    float on=smoothstep(.05,.3,v.y), ring=clamp((d-1.)*rpx+max(1.4,rpx*.045)+.5,0.,1.);
    c=mix(night?lch(.72,.10*C,turn):lch(.50,.13*C,turn),lit,on);
    a*=mix(.7,mix(.07,.9,ring),on)*smoothstep(1.,2.5,rpx);
  }
  else if(kind<4.5){ a=pow(max(0.,1.-d),1.7)*v.y; c=lit; add=night?.25:.8; }
  /* A lump of something: food on its way, a smelling tip, a scrap. */
  else if(kind<5.5){ c=(night?lch(.72,.10*C,turn):lch(.54,.10*C,turn))*mix(.72,1.18,ball)+gleam*.25*smoothstep(3.,7.,rpx); }
  else if(kind<6.5){ c=night?vec3(.95,.85,1.):vec3(.30,.14,.38); a=mix(a,pow(max(0.,1.-d*d),1.5),m.w)*v.y; }
  else if(kind<7.5){
    /* An eye: a dark lens in a coloured ring that looks somewhere, and blinks. m.z is where to, m.w how far the
       lid is down. Those that only tell light from dark are a red spot under a lens. */
    vec2 to=vec2(cos(m.z),sin(m.z))*.26*v.y, p=uv-to; float i=length(p), lid=clamp(((abs(uv.y)-(1.-m.w)*1.02)*rpx)+.5,0.,1.)*step(.02,m.w);
    vec3 ring=night?lch(.86,.09*C,turn):lch(.93,.05*C,turn), skin=night?lch(.50,.10*C,turn):lch(.74,.10*C,turn);
    c=mix(ring,mix(ring,night?lch(.60,.15*C,turn):lch(.52,.16*C,turn),.9),clamp((.80-i)*rpx+.5,0.,1.));
    c=mix(c,v.y>.5?vec3(.05,.02,.09):lch(.48,.17,.06),clamp(((v.y>.5?.52:.66)-i)*rpx+.5,0.,1.)); c*=mix(.70,1.08,ball);
    c+=smoothstep(.22,.08,length(uv-vec2(-.28,.36)))*.85+smoothstep(.5,.0,length(uv-vec2(.26,-.34)))*.16;
    c=mix(c,skin*mix(.8,1.1,ball),lid);
    c=mix(c,night?lch(.30,.07*C,turn):lch(.36,.11*C,turn),clamp((d-1.)*rpx+max(1.,rpx*.12)+.5,0.,1.)*.9);
  }
  else if(kind<8.5){
    /* A mouth: lips in the colour of what it digests best, round a hole that opens. */
    vec2 p=vec2(uv.x*cos(m.z)+uv.y*sin(m.z),uv.y*cos(m.z)-uv.x*sin(m.z)); float w=length(p*vec2(1.,1.15)), hole=mix(.12,.74,clamp(v.y,0.,1.));
    a=clamp((1.-w)*rpx+.5,0.,1.); c=(night?lch(.72,.15*C,turn):lch(.54,.15*C,turn))*mix(.75,1.15,ball);
    c=mix(c,night?vec3(.07,.01,.07):vec3(.24,.04,.16),clamp((hole-length(p*vec2(.9,mix(2.4,1.15,v.y))))*rpx+.5,0.,1.));
  }
  else { /* A bubble of water that it has to pump out again and again. */
    float edge=clamp((d-1.)*rpx+max(1.,rpx*.13)+.5,0.,1.); c=night?lch(.90,.05*C,turn):lch(.99,.01,turn); if(!night&&edge>.5) c=lch(.55,.09*C,turn);
    a*=max(edge*.75,max(gleam*.95,night?.10:.45));
  }
  c*=mix(night?.74:.95,1.,light); a*=m.y;
  o=vec4(c*a,a*add);
}`;
function program(vert, frag) {
  const p = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, vert], [gl.FRAGMENT_SHADER, frag]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
    gl.attachShader(p, s);
  }
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
  const u = {}, count = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
  for (let i = 0; i < count; i++) { const {name} = gl.getActiveUniform(p, i); u[name] = gl.getUniformLocation(p, name); }
  return {p, u};
}

function setupGL() {
  field = program(`#version 300 es
in vec2 corner; void main(){ gl_Position=vec4(corner,0,1); }`, FIELD_FRAG);
  hides = program(SKIN_VERT, SKIN_FRAG); hairs = program(HAIR_VERT, HAIR_FRAG); organs = program(ORGAN_VERT, ORGAN_FRAG);
  const fill = (kind, data) => { const b = gl.createBuffer(); gl.bindBuffer(kind, b); gl.bufferData(kind, data, gl.STATIC_DRAW); return b; };
  const quad = fill(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]));
  const strip = fill(gl.ARRAY_BUFFER, new Float32Array(Array.from({length: SEGMENTS + 1}, (_, i) => [i / SEGMENTS, -1, i / SEGMENTS, 1]).flat()));
  for (const [g, corners] of [[field, quad], [organs, quad], [hairs, strip]]) {
    g.vao = gl.createVertexArray();
    gl.bindVertexArray(g.vao); gl.bindBuffer(gl.ARRAY_BUFFER, corners);
    const c = gl.getAttribLocation(g.p, 'corner');
    gl.enableVertexAttribArray(c); gl.vertexAttribPointer(c, 2, gl.FLOAT, false, 0, 0);
  }
  for (const [g, names] of [[organs, ['place', 'look', 'more']], [hairs, ['base', 'form', 'wave', 'look']]]) {
    gl.bindVertexArray(g.vao); g.buf = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, g.buf);
    names.forEach((n, i) => { const l = gl.getAttribLocation(g.p, n); gl.enableVertexAttribArray(l); gl.vertexAttribPointer(l, 4, gl.FLOAT, false, 16 * names.length, 16 * i); gl.vertexAttribDivisor(l, 1); });
  }
  hides.vao = gl.createVertexArray(); gl.bindVertexArray(hides.vao);
  hides.buf = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, hides.buf);
  for (const [n, size, at] of [['at', 2, 0], ['uv', 2, 8], ['turn', 2, 16], ['row', 1, 24]]) { const l = gl.getAttribLocation(hides.p, n); gl.enableVertexAttribArray(l); gl.vertexAttribPointer(l, size, gl.FLOAT, false, 28, at); }
  hides.index = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, hides.index);
  gl.bindVertexArray(null);
  const texture = (unit, wrap, filter, ...image) => { gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, gl.createTexture()); for (const [k, v] of [[gl.TEXTURE_WRAP_S, wrap], [gl.TEXTURE_WRAP_T, wrap], [gl.TEXTURE_MIN_FILTER, filter], [gl.TEXTURE_MAG_FILTER, filter]]) gl.texParameteri(gl.TEXTURE_2D, k, v); if (image.length) gl.texImage2D(gl.TEXTURE_2D, 0, ...image, null); };
  for (const unit of [0, 1]) texture(unit, gl.REPEAT, gl.LINEAR, gl.RGBA8, W, H, 0, gl.RGBA, gl.UNSIGNED_BYTE);
  texture(2, gl.REPEAT, gl.NEAREST);
  texture(3, gl.CLAMP_TO_EDGE, gl.LINEAR, gl.R16F, TILE * TILES, TILE * TILES, 0, gl.RED, gl.FLOAT);
  texture(4, gl.CLAMP_TO_EDGE, gl.NEAREST, gl.RGBA32F, ROW / 4, ROWS, 0, gl.RGBA, gl.FLOAT);
  painted = laid = -1;
  for (const p of [...puppets.values(), ...ghosts]) release(p);
}
let painted = -1, laid = -1, worlds = 0, grain = [];

/* ---------- skins ---------- */
const free = Array.from({length: TILES * TILES}, (_, i) => TILES * TILES - 1 - i);
function release(p) { if (p.tile >= 0) free.push(p.tile); p.tile = -1; p.skin = null; p.skinned = -1; }
/* Have the simulator wrap a body, and learn where its mouth, its rump and its sense organs sit. */
function wrap(p) {
  const a = p.a, o = p.o;
  if (a !== view.agents || !sim.pm_skin(o / AGENT)) return;
  if (p.tile < 0) { if (!free.length) return; p.tile = free.pop(); }
  const [wide, high, x0, y0, step] = buffer(12), rim = buffer(11).slice();
  gl.activeTexture(gl.TEXTURE3);
  gl.texSubImage2D(gl.TEXTURE_2D, 0, p.tile % TILES * TILE, Math.floor(p.tile / TILES) * TILE, wide, high, gl.RED, gl.FLOAT, buffer(10));
  p.skin = {wide, high, x0, y0, step, rim, n: rim.length / 5}; p.skinned = tick();
  const far = w => { const u = Math.cos(w), v = Math.sin(w); let best = -1e9, at = 0; for (let i = 0; i < rim.length; i += 5) { const m = rim[i] * u + rim[i + 1] * v - .7 * Math.abs(rim[i + 1] * u - rim[i] * v); if (m > best) { best = m; at = i; } } return at; };
  const spot = i => [rim[i], rim[i + 1], rim[i + 2], rim[i + 3]];
  p.mouth = spot(far(0)); p.rump = spot(far(Math.PI)); p.far = far; p.organs = null;
}
/* Cells that were born or pushed aside since the skin was made show that it no longer fits. */
function outgrown(p) {
  if (!p.skin) return 2;
  const since = tick() - p.skinned;
  if (!since || p.a !== view.agents) return 0;
  if (since > 60) return 1;
  for (let i = 0, k = p.from * CELL; i < p.states; i++, k += CELL) if (p.c[k + 9] < 13 + since || Math.abs(p.c[k] - p.c[k + 2]) + Math.abs(p.c[k + 1] - p.c[k + 3]) > .004) return since > (cam.s > 14 ? 0 : 5) ? 1 : 0;
  return 0;
}

/* ---------- what is sent to the screen ---------- */
class Heap {
  constructor(stride, kind = Float32Array) { this.stride = stride; this.kind = kind; this.data = new kind(stride * 1024); this.n = 0; }
  /* Room for one more; the caller fills it in. */
  next() { const at = this.n++ * this.stride; if (at + this.stride > this.data.length) { const b = new this.kind(this.data.length * 2); b.set(this.data); this.data = b; } return at; }
  get used() { return this.data.subarray(0, this.n * this.stride); }
}
const mesh = new Heap(7), faces = new Heap(3, Uint32Array), strands = new Heap(16), lumps = new Heap(12), info = new Float32Array(ROWS * ROW);
let layer = 0;
/* A lump: place, radius, kind; colour, and two numbers that depend on the kind; strength and two more. */
function put(x, y, r, kind, hue, p = 0, v = 0, plain = 0, strong = 1, e = 0, f = 0) {
  const i = lumps.next(), d = lumps.data;
  d[i] = x; d[i + 1] = y; d[i + 2] = r; d[i + 3] = kind; d[i + 4] = hue; d[i + 5] = p; d[i + 6] = v; d[i + 7] = plain; d[i + 8] = layer; d[i + 9] = strong; d[i + 10] = e; d[i + 11] = f;
}
const PI = Math.PI, angle = () => Math.atan2(S, C);
/* A strand: root, direction, length; thickness at both ends, curl; wave; colour, and hurt or, if negative, hardness. */
function lash(x, y, w, L, r0, r1, curl, amp, phase, waves, hue, tint, plain) {
  const i = strands.next(), d = strands.data;
  d[i] = x; d[i + 1] = y; d[i + 2] = w; d[i + 3] = L; d[i + 4] = r0; d[i + 5] = r1; d[i + 6] = curl; d[i + 8] = amp; d[i + 9] = phase; d[i + 10] = waves; d[i + 11] = layer + 3e-4; d[i + 12] = hue; d[i + 13] = tint; d[i + 14] = plain;
}
function drawSkin(p, row) {
  const s = p.skin, L = p.L * p.k, fine = L * cam.s < 30 ? 2 : 1, across = (s.wide - 1) * s.step, up = (s.high - 1) * s.step;
  const nx = clamp(Math.ceil(across / (.5 * fine)), 4, p.wavy ? 28 : 18), ny = clamp(Math.ceil(up / ((p.wavy && !p.flap ? .9 : .5) * fine)), 2, p.wavy && !p.flap ? 8 : 18), first = mesh.n;
  for (let j = 0; j <= ny; j++) for (let i = 0; i <= nx; i++) {
    const x = s.x0 + across * i / nx, y = s.y0 + up * j / ny;
    place(p, x, y);
    const v = mesh.next(), d = mesh.data;
    d[v] = X; d[v + 1] = Y; d[v + 2] = x; d[v + 3] = y; d[v + 4] = C; d[v + 5] = S; d[v + 6] = row;
    if (i && j) { const k = first + j * (nx + 1) + i, a = faces.next(), b = faces.next(), e = faces.data; e[a] = e[b + 2] = k - nx - 1; e[a + 1] = e[b] = k - 1; e[a + 2] = k; e[b + 1] = k - nx - 2; }
  }
}
function describeSkin(p, row, z) {
  const a = p.a, o = p.o, s = p.skin, plain = a[o + A.flags] & 16 ? 1 : 0;
  /* A line around the one that is followed, and a thinner one around its relatives. */
  const mark = !chosen || p.dead ? 0 : (p.id === chosen.id ? .3 + .6 * Math.min(1, Math.exp((chosen.since - performance.now()) / 900)) : a[o + A.kind] === chosen.kind ? .22 : 0) * (1 - ease(cam.s, INSIDE, INSIDE + 25));
  info.set([a[o + A.hue], mod(a[o + A.hue] + a[o + A.dye], 1), Math.round(a[o + A.bands]), a[o + A.leaf], a[o + A.shell], p.flinch, p.vigour, Math.min(1, p.dead), Math.max(.6, a[o + A.reach]), a[o + A.arms], p.id % 97 + .31, plain,
    s.x0, s.y0, s.step, z, s.wide, s.high, p.tile % TILES * TILE, Math.floor(p.tile / TILES) * TILE, mark, Math.min(.5, 7 / cam.s), (p.id === chosen?.id ? .9 : .5) / cam.s, 0], row * ROW);
}
const HAIRS = [SCENT, WARM, FLOW, WALL], EYES = [BODY, BULK, LIGHT];
function drawBody(p) {
  const a = p.a, c = p.c, o = p.o, hue = a[o + A.hue], plain = a[o + A.flags] & 16 ? 1 : 0, n = a[o + A.count], R = a[o + A.r], z = p.size * p.k, fade = clamp(1 - 1.4 * p.dead, 0, 1);
  const shell = a[o + A.shell], spine = a[o + A.spine], bite = a[o + A.bite], root = a[o + A.root], wide = a[o + A.width], rim = p.skin.rim, hurt = p.flinch, close = cam.s > 11, top = layer, still = cam.s > INSIDE ? .4 : 1;
  const inside = ease(cam.s, INSIDE * .8, INSIDE * 1.25);
  /* On the outside. */
  if (!p.dead) {
    if (cam.s > 5 && root < .5 && wide < 1.25) { place(p, p.rump[0] + .12, p.rump[1]); lash(X, Y, angle() + PI, (1 + .9 * R) * (1 - root) * z, .11 + .02 * R, .018, 0, (.12 + .10 * R) * (.35 + .8 * p.effort) * z * still, p.phase - 5.6, 6.5, hue, hurt, plain); }
    if (close) for (let i = 0, k = 0; i < rim.length; i += 5, k++) {
      const beard = root > .15 && k % 2 === 0, cilia = !beard && root <= .5 && wide >= 1.25, thorn = spine > .06 && k % 3 === 0;
      if (!beard && !cilia && !thorn) continue;
      place(p, rim[i] - .07 * rim[i + 2], rim[i + 1] - .07 * rim[i + 3]);
      const w = angle() + Math.atan2(rim[i + 3], rim[i + 2]), own = Math.sin(k * 2.4 + p.id);
      if (thorn) lash(X, Y, w + .12 * own, (.18 + .85 * spine) * (1 + .35 * hurt) * z, .1, .008, .1 * own, 0, 0, 0, hue, -1, plain);
      else if (beard) lash(X, Y, w + .3 * own, (.25 + .75 * root) * (1 + .15 * own) * z, .055, .03, 1.1 * own + .3 * Math.sin(clock * 1.1 + k), .03, clock * 1.7 + k, 4, hue, hurt, plain);
      /* They beat one after the other, so that waves run round the body: a stiff stroke, a limp return. */
      else { const q = p.phase * 2 - rim[i + 4], s = Math.sin(q + .5 * Math.sin(q)); lash(X, Y, w - .55 * s * still, .5 * z, .036, .012, (.5 * Math.cos(q) - .5 * s) * still, 0, 0, 0, hue, hurt, plain); }
    }
    if (p.cord > 0 && p.mother && !p.mother.dead) cord(p, p.mother, [0, 0], .16 * Math.min(1, p.cord * 2), hue, plain);
    const tied = a[o + A.tie] && puppets.get(a[o + A.tie]);
    if (tied && tied.skin) { const i = tied.far(a[o + A.slot]); cord(p, tied, [tied.skin.rim[i], tied.skin.rim[i + 1]], .2, hue, plain); }
  }
  /* Jaws swing open and shut at either side of the mouth. */
  const [mx, my] = p.mouth;
  if (bite > .08 && !p.dead) for (const m of [-1, 1]) { place(p, mx - .2, my + m * (.2 + .1 * bite)); layer = top - 2e-4; lash(X, Y, angle() + m * (.25 + .85 * p.gape), (.45 + .75 * bite) * z, .15 + .07 * bite, .01, -m * (1.2 + .2 * p.gape), 0, 0, 0, hue, -.9, plain); layer = top; }
  if (close && !p.dead) feel(p, hue, plain, hurt, z, top);
  /* On the inside. */
  layer = top - 1e-4;
  const see = mix(.46 * ease(cam.s, 7, 18), 1, inside) * fade;
  const born = i => Math.min(1, .35 + c[(p.from + i) * CELL + 9] / 12);
  if (see > .02) {
    if (p.states > 4 && !p.dead && inside < .9 && cam.s > 9) { const [x, y] = p.rump, f = p.vac < .9 ? Math.sqrt(p.vac / .9) : (1 - p.vac) * 10; place(p, x * .72, y * .72); put(X, Y, (.12 + .3 * Math.min(1, R / 2.5)) * f * z, 9, hue, 0, 0, plain, see * 1.3 * (1 - inside)); }
    for (let i = 0; i < p.states; i++) { const k = (p.from + i) * CELL, d = p.dead * .8; place(p, c[k] * (1 + d), c[k + 1] * (1 + d)); put(X, Y, c[k + 4] * born(i) * z * (1 - .4 * p.dead), 2, hue, p.glow[i] * fade, c[k + 6], plain, see, inside); }
    if (!p.dead) for (let i = p.states; i < n; i++) {
      const k = (p.from + i) * CELL, on = clamp((c[k + 5] - .05) / .25, 0, 1), w = c[k + 8] * 2.4;
      /* Many contexts share a centre, so granules are scattered around it. */
      place(p, c[k] + (1 - on) * .42 * Math.cos(w), c[k + 1] + (1 - on) * .42 * Math.sin(w));
      put(X, Y, mix(.075, c[k + 4] * 1.5, on) * z, 3, hue, c[k + 5], 0, plain, mix(see * .5, 1, inside));
    }
  }
  if (cam.s > 7) for (const g of p.gulps) { const e = ease(g.e, 0, 1), old = clamp((6 - g.age) / 4, 0, 1) * Math.min(1, g.age * 3); if (!old) continue; place(p, mix(g.x, g.tx, e), mix(g.y, g.ty, e)); put(X, Y, .25 * (.45 + .55 * old) * z, 5, wheelOf(g.kind, hue), 0, 0, 0, .62 * old * (1 - inside) * fade); }
  /* Belief is light that runs from cell to cell. */
  for (let i = 0; i < p.states; i++) { const q = p.glow[i] * fade; if (q > .06) { const k = (p.from + i) * CELL; place(p, c[k], c[k + 1]); put(X, Y, Math.max(Math.min(.8, .4 + .07 * p.states) * z, 6 / cam.s), 4, hue, .8 * q, 0, 0); } }
  place(p, mx - .1, my);
  put(X, Y, (.17 + .03 * R) * (1 + .5 * p.gape) * z, 8, a[o + A.mouth], p.gape, 0, 0, fade, angle());
  layer = top;
}
const wheelOf = (kind, hue) => kind < 3 ? FOOD[kind][1] : mod(hue === undefined ? 0 : hue, 1);
function cord(p, to, [u, v], r, hue, plain) {
  const x = p.X, y = p.Y; place(p, p.rump[0], p.rump[1]); const ax = X, ay = Y;
  face(to); to.X = x + near(to.X - x, W); to.Y = y + near(to.Y - y, H); place(to, u, v);
  const dx = X - ax, dy = Y - ay, L = Math.hypot(dx, dy);
  if (L > .05 && L < 14) lash(ax, ay, Math.atan2(dy, dx), L, r, r * .8, 0, .12 * Math.min(1, L), clock * 2.3, 3.1, hue, 0, plain);
}
/* Sense organs sit on whatever sticks out furthest their way. Hairs feel about; eyes follow what is near, and
   widen when it does something only to find out. */
function feel(p, hue, plain, hurt, z, top) {
  const a = p.a, o = p.o, rim = p.skin.rim;
  if (a !== view.agents && !p.organs) return;
  p.organs ??= Array.from({length: a[o + A.organs]}, (_, i) => { const [kind, w, tune, far] = view.organs.subarray((a[o + A.organ] + i) * 4, (a[o + A.organ] + i) * 4 + 4); return {kind, tune, far, at: [-1, 1].map(m => p.far(m * clamp(Math.abs(near(w, 2 * PI)), .3, PI - .25)))}; })
    /* Copied genes make organs that would sit on top of each other. */
    .filter((g, j, all) => { const eye = EYES.includes(g.kind), reach = eye ? .55 : .16; return !all.slice(0, j).some(b => EYES.includes(b.kind) === eye && Math.hypot(rim[b.at[0]] - rim[g.at[0]], rim[b.at[0] + 1] - rim[g.at[0] + 1]) < reach); });
  p.organs.forEach(({kind, tune, far, at}, j) => at.forEach((i, side) => {
    const m = side ? 1 : -1, [x, y, u, v] = [rim[i], rim[i + 1], rim[i + 2], rim[i + 3]];
    if (HAIRS.includes(kind)) {
      place(p, x - .08 * u, y - .08 * v);
      const L = (.45 + .055 * Math.min(far, 12)) * z, w = angle() + Math.atan2(v, u) + .22 * Math.sin(clock * 1.7 + j * 2 + side * 1.3 + p.id), curl = -.45 * m + .5 * Math.sin(clock * 1.15 + j + side * 2 + p.id) - m * .9 * hurt;
      lash(X, Y, w, L, .05, .018, curl, 0, 0, 0, hue, hurt, plain);
      if (kind === SCENT) { const e = Math.abs(curl) < .02 ? [Math.cos(w), Math.sin(w)] : [(Math.sin(w + curl) - Math.sin(w)) / curl, (Math.cos(w) - Math.cos(w + curl)) / curl]; put(X + L * e[0], Y + L * e[1], .1 * z, 5, tune); }
    }
    if (EYES.includes(kind)) {
      const light = kind === LIGHT; place(p, x - .12 * u, y - .12 * v);
      let to = p.h + .5 * Math.sin(clock * .6 + p.id);
      if (!light && p.mark && !p.mark.dead) to = Math.atan2(near(p.mark.y - Y, H), near(p.mark.x - X, W));
      layer = top - 3e-4; put(X, Y, (light ? .12 : .18) * (1 + .5 * p.wide) * z, 7, hue, light ? 0 : 1, 0, plain, 1, to, p.blink > 0 ? Math.sin(PI * Math.min(1, p.blink)) : 0); layer = top;
    }
  }));
}
/* Specks that show where the water goes. They are not part of the simulation. Bodies push them aside. */
const motes = Array.from({length: 620}, (_, i) => ({x: Math.random() * W, y: Math.random() * H, vx: 0, vy: 0, age: Math.random(), far: i % 7 === 0 ? 1 : 0}));
function drift(ticks, dt, hw, hh, seen) {
  for (const m of motes) {
    const [u, v] = current(m.x, m.y), x = cam.x + near(m.x - cam.x, W), y = cam.y + near(m.y - cam.y, H), here = Math.abs(x - cam.x) < hw + 2 && Math.abs(y - cam.y) < hh + 2;
    if (here && dt && cam.s > 6) for (const p of seen) {
      const dx = x - p.X, dy = y - p.Y, r = p.L + .8, d = dx * dx + dy * dy;
      if (d < r * r) { const q = Math.sqrt(d) + .1, f = (1 - q / r) * Math.min(1, 6 * dt); m.vx += (p.vx * .8 + dx / q * 2 - dy / q * p.vh * .4 * q) * f; m.vy += (p.vy * .8 + dy / q * 2 + dx / q * p.vh * .4 * q) * f; }
    }
    const drag = Math.exp(-2.2 * dt); m.vx *= drag; m.vy *= drag;
    m.x = mod(m.x + u * ticks + m.vx * dt, W); m.y = mod(m.y + v * ticks + m.vy * dt, H); m.age += ticks / 260;
    if (m.age > 1 || view.ground[4 * (Math.floor(m.y) % H * W + Math.floor(m.x) % W) + 3] < 135) { m.x = Math.random() * W * .9999; m.y = Math.random() * H * .9999; m.age = m.vx = m.vy = 0; }
    if (!here) continue;
    const strong = Math.sin(PI * Math.min(1, m.age)), run = Math.min(1, 3 * Math.hypot(u, v) + .25 * Math.hypot(m.vx, m.vy));
    /* Some float high above the ground, out of focus. */
    if (m.far) { put(x, y, .9, 6, 0, (dark ? .10 : .08) * strong, 0, 0, 1, 0, 1); continue; }
    const tx = u * 1.7 + m.vx * .05, ty = v * 1.7 + m.vy * .05;
    for (let i = 0; i < 6; i++) put(x - tx * i, y - ty * i, Math.max(.07, .7 / cam.s), 6, 0, (dark ? .55 : .42) * Math.max(.22, run) * strong * (1 - i / 6), 0, 0);
  }
}
function drawSpecks() {
  for (const s of specks) {
    if (s.to) {
      const p = s.to; if (!p.skin || !p.drawn) continue;
      if (s.age < 0) continue;
      const e = 1 - (1 - s.age) ** 2, r = s.r * (1 - e);
      if (s.x !== undefined) { place(p, p.mouth[0], p.mouth[1]); const u = cam.x + near(s.x - cam.x, W), v = cam.y + near(s.y - cam.y, H), f = s.age * s.age; put(mix(u, X, f), mix(v, Y, f), s.size * (1.1 - .5 * s.age), 5, wheelOf(3, s.hue), 0, 0, 0, .95); continue; }
      place(p, p.mouth[0] + r * Math.cos(s.w + s.turn * e), p.mouth[1] + r * Math.sin(s.w + s.turn * e));
      put(X, Y, s.size * (1.15 - .5 * s.age), 5, wheelOf(s.kind), 0, 0, 0, Math.min(1, s.age * 6));
    } else put(cam.x + near(s.x - cam.x, W), cam.y + near(s.y - cam.y, H), s.size * (1 + .4 * s.age), 5, wheelOf(s.kind, s.hue), 0, 0, 0, (1 - s.age) * .8);
  }
}
let seen = [];
function draw(t, dt, ticks) {
  const g = p => { gl.useProgram(p.p); gl.bindVertexArray(p.vao); for (const [n, ...v] of [['cam', cam.x, cam.y], ['half_', glc.width / 2, glc.height / 2]]) gl.uniform2f(p.u[n], ...v); for (const [n, v] of [['scale', cam.s * dpr * sharp], ['day', (tick() + t) / DAY % 1], ['dark', dark ? 1 : 0], ['clock', clock % 1000]]) if (p.u[n]) gl.uniform1f(p.u[n], v); };
  const tint = (p, name, k) => gl.uniform3fv(p.u[name], tone[k].map(v => v / 255));
  gl.viewport(0, 0, glc.width, glc.height);
  if (painted !== tick()) {
    painted = tick();
    for (const [unit, data] of [[1, view.water], [0, view.ground]]) { gl.activeTexture(gl.TEXTURE0 + unit); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, data); }
    /* Another world, or a lost context: the kinds of ground have to be laid out again. */
    if (laid !== worlds) { laid = worlds; gl.activeTexture(gl.TEXTURE2); gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, W, H, 0, gl.RED, gl.UNSIGNED_BYTE, view.coat); }
  }
  /* The grain turns the short way when a lock changes. Half a turn is no turn. */
  for (let k = 0; k < COATS; k++) { const to = view.stats[LOCKS + k]; grain[k] = calm.matches || grain[k] === undefined ? to : grain[k] + near(to - grain[k], 1) * .06; }
  gl.disable(gl.BLEND); gl.disable(gl.DEPTH_TEST); gl.depthMask(true); gl.clearDepth(1); gl.clear(gl.DEPTH_BUFFER_BIT);
  g(field);
  gl.uniform1i(field.u.ground, 0); gl.uniform1i(field.u.water, 1); gl.uniform1i(field.u.coat, 2);
  gl.uniform2fv(field.u['grain[0]'], grain.flatMap(v => [Math.cos(PI * v), Math.sin(PI * v)]));
  for (const [u, k] of [['slide', 'slide'], ['alga', 'alga'], ['rot', 'rot'], ['mat_', 'mat'], ['rock', 'rock'], ['deep', 'deep'], ['warm', 'warm']]) tint(field, u, k);
  gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

  /* Who is in view, the youngest on top. */
  mesh.n = faces.n = strands.n = lumps.n = 0;
  const hw = vw / 2 / cam.s, hh = vh / 2 / cam.s, all = [...ghosts, ...[...puppets.values()].sort((a, b) => a.id - b.id)];
  /* Nothing may lie over the one that is looked into. */
  const open = cam.s > INSIDE && chosen && all.findIndex(p => p.id === chosen.id);
  if (open > 0) all.push(...all.splice(open, 1));
  seen = [];
  const stale = [];
  for (const p of all) {
    const m = p.L * 1.3 + 2.5; p.drawn = false; p.at = [];
    face(p);
    for (const dx of [-W, 0, W]) for (const dy of [-H, 0, H]) if (Math.abs(p.X + dx - cam.x) < hw + m && Math.abs(p.Y + dy - cam.y) < hh + m) p.at.push([dx, dy]);
    if (!p.at.length) { if (!p.dead && p.tile >= 0 && free.length < 40) release(p); continue; }
    p.drawn = true; seen.push(p);
    const old = p.dead ? 0 : outgrown(p); if (old) stale.push([old, p]);
  }
  /* New skins first, then the ones that fit worst, as far as time allows. */
  const until = performance.now() + 3; let first = true;
  for (const [old, p] of stale.sort((a, b) => b[0] - a[0] || a[1].skinned - b[1].skinned)) if (old > 1 || first || performance.now() < until) { wrap(p); first = false; }
  seen = seen.filter(p => p.skin).slice(0, ROWS);
  layer = .999; const below = lumps.n; drift(calm.matches ? 0 : Math.min(ticks, 8), calm.matches ? 0 : dt, hw, hh, seen); const floating = lumps.n - below;
  seen.forEach((p, i) => {
    const z = .99 - 1.98 * (i + 1) / (ROWS + 1);
    describeSkin(p, i, z); layer = z;
    for (const [dx, dy] of p.at) { face(p, dx, dy); drawSkin(p, i); drawBody(p); }
    face(p);
  });
  layer = -.995; drawSpecks();

  gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  const send = (p, heap) => { gl.bindBuffer(gl.ARRAY_BUFFER, p.buf); gl.bufferData(gl.ARRAY_BUFFER, heap.used, gl.DYNAMIC_DRAW); };
  if (seen.length) {
    gl.activeTexture(gl.TEXTURE4); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, ROW / 4, seen.length, gl.RGBA, gl.FLOAT, info.subarray(0, seen.length * ROW));
    g(hides); gl.uniform1i(hides.u.skins, 3); gl.uniform1i(hides.u.info, 4); tint(hides, 'alga', 'alga'); tint(hides, 'ink', 'ink'); send(hides, mesh);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, faces.used, gl.DYNAMIC_DRAW);
    gl.uniform1f(hides.u.under, 1); gl.drawElements(gl.TRIANGLES, faces.n * 3, gl.UNSIGNED_INT, 0);
  }
  g(organs); tintLit(); send(organs, lumps);
  if (floating) gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, floating);
  gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL);
  if (seen.length) { g(hides); gl.uniform1f(hides.u.under, 0); gl.drawElements(gl.TRIANGLES, faces.n * 3, gl.UNSIGNED_INT, 0); }
  gl.depthMask(false);
  if (strands.n) { g(hairs); send(hairs, strands); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 2 * SEGMENTS + 2, strands.n); }
  if (lumps.n > floating) { g(organs); gl.bindBuffer(gl.ARRAY_BUFFER, organs.buf); gl.bufferData(gl.ARRAY_BUFFER, lumps.data.subarray(floating * 12, lumps.n * 12), gl.DYNAMIC_DRAW); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, lumps.n - floating); }
  gl.depthMask(true); gl.disable(gl.DEPTH_TEST);
}
const tintLit = () => gl.uniform3fv(organs.u.lit, tone.lit.map(v => v / 255));
