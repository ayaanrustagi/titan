import{B as ee,E as he,G as te,I as fe,b as K,i as Y,j as Q,m as X,n as ve,o as F,p as V,r as ge,s as M,t as Z,y as J}from"./app-D3WCIM7B.js";var q={panel:[2560,1664],points:[1470,956],atlas:[1463,1499],parts:{window:{at:[552,163,2007,1473],in:[4,4]},picked:{at:[1580,379,1861,508],in:[4,1322]},label:{at:[1875,1464,2096,1520],in:[396,1322]},settings:{at:[1937,1548,2032,1644],in:[293,1322]},finder:{at:[30,10,693,46],in:[625,1322]},menus:{at:[30,10,738,46],in:[4,1459]}},marks:{size:[250,202],pointer:[0,0,141,202],click:[149,0,250,101],check:[149,101,250,202],pointerSize:[48.76,69.66],pointerHot:[8.71,8.71]},agent:{size:[799,576],arrow:{in:[0,0,176,192],size:[44,48],edge:10},open:{in:[0,192,799,384],size:[199.75,48],edge:10},pick:{in:[0,384,531,576],size:[132.75,48],edge:10}}};var me=`
uniform vec2 uPanel;
uniform vec4 uAt, uIn;
varying vec2 vUv, vAt;
void put(vec2 at, vec2 k) {
  vAt = at;
  vUv = mix(uIn.xy, uIn.zw, k);
  gl_Position = vec4(at.x / uPanel.x * 2.0 - 1.0, 1.0 - at.y / uPanel.y * 2.0, 0.0, 1.0);
}
`,we=`${me}void main() { put(mix(uAt.xy, uAt.zw, position.xy), position.xy); }`,ke=`${me}
uniform vec3 uDock;
uniform float uOpen;
void main() {
  vec2 k = position.xy;
  float curve = 1.0 - smoothstep(0.40, 1.0, uOpen), slide = 1.0 - smoothstep(0.0, 0.74, uOpen);
  float low = mix(uAt.w, uDock.y, smoothstep(0.0, 0.72, curve));
  float y = mix(mix(uAt.y, uDock.y, slide), low, k.y);
  float along = clamp((y - uAt.y) / (uDock.y - uAt.y), 0.0, 1.0);
  float neck = smoothstep(0.0, 1.0, along) * curve;
  float middle = mix((uAt.x + uAt.z) * 0.5, uDock.x, neck), wide = mix(uAt.z - uAt.x, uDock.z, neck);
  put(vec2(middle + (k.x - 0.5) * wide, y), k);
}
`,oe=`
uniform sampler2D uLight, uDark;
uniform vec4 uNight, uAt, uIn;
uniform float uGlass;
const float EDGE = 2.5, BEND = 0.42, SHADOW = 0.16;
/// 1 at the rim and outside, 0 where the glass is flat.
float curve() { return 1.0 - clamp((uNight.z - distance(vAt, uNight.xy)) / uNight.w, 0.0, 1.0); }
float night() { return clamp((uNight.z - distance(vAt, uNight.xy)) / EDGE + 0.5, 0.0, 1.0); }
vec2 bent() {
  float k = curve();
  vec2 away = (vAt - uNight.xy) / max(distance(vAt, uNight.xy), 1.0);
  vec2 uv = vUv + away * (k * k * k * BEND * uNight.w * uGlass) * (uIn.zw - uIn.xy) / (uAt.zw - uAt.xy);
  return clamp(uv, uIn.xy, uIn.zw);
}
/// Light on the rim, strongest at the upper left and the lower right, and a soft shadow around the drop.
/// Works on every layer by itself, because the mix of the layers then gets the same light as each of them.
vec4 glass(vec4 color) {
  if (uGlass <= 0.0) return color;
  float far = distance(vAt, uNight.xy), depth = uNight.z - far, k = curve(), dark = night();
  vec2 away = (vAt - uNight.xy) / max(far, 1.0);
  float side = 0.30 + 0.70 * pow(abs(dot(away, vec2(0.7071, 0.7071))), 1.5);
  float line = exp(-pow(max(depth, 0.0) / (EDGE * 0.9), 2.0)) * 0.62 * side + k * k * k * k * 0.13;
  float shade = exp(-max(-depth, 0.0) / (uNight.w * 0.38)) * SHADOW * (1.0 - dark);
  color.rgb *= 1.0 - shade * uGlass;
  color.rgb += (color.a - color.rgb) * line * dark * uGlass;
  return color;
}
`,xe=`
varying vec2 vUv, vAt;
uniform float uShow, uShade;
${oe}
void main() {
  vec4 color = mix(texture2D(uLight, vUv), texture2D(uDark, bent()), night()) * uShow;
  color.rgb *= 1.0 - uShade;
  gl_FragColor = glass(color);
}
`,Ee=`
varying vec2 vUv, vAt;
${oe}
float grain(vec2 at) { return fract(52.9829189 * fract(dot(floor(at), vec2(0.06711056, 0.00583715)))); }
void main() {
  vec4 color = glass(vec4(mix(texture2D(uLight, vUv).rgb, texture2D(uDark, bent()).rgb, night()), 1.0));
  gl_FragColor = vec4(color.rgb + (grain(vAt) - 0.5) * 1.6 / 255.0, 1.0);
}
`,ye=`
varying vec2 vUv, vAt;
uniform float uShow, uCorner;
${oe}
void main() {
  vec2 half_ = (uAt.zw - uAt.xy) * 0.5, q = abs(vAt - (uAt.xy + uAt.zw) * 0.5) - half_ + uCorner;
  float edge = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - uCorner;
  float show = uShow * clamp(0.5 - edge, 0.0, 1.0);
  gl_FragColor = vec4(mix(texture2D(uLight, vUv).rgb, texture2D(uDark, vUv).rgb, night()) * show, show);
}
`,Te=`
varying vec2 vUv, vAt;
uniform sampler2D uMarks;
void main() { gl_FragColor = texture2D(uMarks, vUv); }
`,Ae=`
varying vec2 vUv, vAt;
uniform sampler2D uAgent;
uniform float uShow;
void main() { gl_FragColor = texture2D(uAgent, vUv) * uShow; }
`,be=`
varying vec2 vUv, vAt;
uniform vec2 uTip;
uniform vec3 uRing;   // radius, width, light
void main() {
  float far = abs(length(vAt - uTip) - uRing.x), px = 1.2;
  float line = 1.0 - smoothstep(uRing.y * 0.5 - px, uRing.y * 0.5 + px, far), shade = exp(-far * far / (uRing.y * uRing.y * 3.0)) * 0.3;
  gl_FragColor = vec4(vec3(line), line + shade * (1.0 - line)) * uRing.z;
}
`,Re=`
varying vec2 vUv, vAt;
uniform sampler2D uMarks;
uniform vec4 uBody, uClick, uCheck;
uniform vec3 uShow, uBlue, uOrange, uGreen;
uniform vec2 uMiddle;
uniform float uUnit, uTap, uLevels[5];

float body(vec2 p) {
  float corner = uBody.z, flare = uBody.w;
  vec2 q = vec2(abs(p.x) - uBody.x + corner, p.y - uBody.y + corner);
  vec2 o = max(q, 0.0);
  // A power of 2.5 instead of 2 gives the smooth corners of the system.
  float round_ = pow(pow(o.x, 2.5) + pow(o.y, 2.5), 0.4) + min(max(q.x, q.y), 0.0) - corner;
  vec2 f = vec2(abs(p.x) - uBody.x - flare, p.y - flare);
  float wing = f.x < 0.0 && f.y < 0.0 && abs(p.x) > uBody.x - 1.0 ? flare - length(f) : 1e3;
  return min(round_, wing);
}

/// A symbol comes out of a blur while it grows, like the symbols of the system when one takes the place of another.
float mark(vec4 where_, vec2 p, float size, float show) {
  vec2 k = p / (size * mix(0.62, 1.0, show)) + 0.5;
  float inside = step(0.0, min(k.x, k.y)) * step(max(k.x, k.y), 1.0);
  return texture2D(uMarks, mix(where_.xy, where_.zw, clamp(k, 0.0, 1.0)), 3.2 * (1.0 - show)).a * inside * show;
}

float wave(vec2 p) {
  float most = 0.0;
  for (int i = 0; i < 5; i++) {
    float tall = (1.7 + 8.0 * uLevels[i] * uShow.x) * uUnit, thin = 1.7 * uUnit;
    vec2 q = vec2(p.x - (float(i) - 2.0) * 6.2 * uUnit, max(abs(p.y) - tall + thin, 0.0));
    most = max(most, clamp(0.5 - (length(q) - thin), 0.0, 1.0));
  }
  return most;
}

void main() {
  float inside = clamp(0.5 - body(vec2(vAt.x - uMiddle.x, vAt.y)), 0.0, 1.0);
  vec2 p = vAt - vec2(uMiddle.y, uBody.y * 0.5);
  float side = 33.0 * uUnit;
  vec3 light = uBlue * wave(p / mix(0.7, 1.0, uShow.x)) * uShow.x
    + uOrange * mark(uClick, p, side * (1.0 - 0.16 * uTap), uShow.y) + uGreen * mark(uCheck, p, side, uShow.z);
  gl_FragColor = vec4(light * inside, inside);
}
`,De=`
varying vec2 vUv;
uniform sampler2D uPicture;
void main() {
  vec3 c = texture2D(uPicture, vUv).rgb;
  gl_FragColor = vec4(mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c)), 1.0);
}
`,Se="varying vec2 vUv; void main() { vUv = position.xy; gl_Position = vec4(position.xy * 2.0 - 1.0, 0.0, 1.0); }";var{panel:ae,points:Ne,parts:b}=q,s=ae[0]/Ne[0],B={width:179,height:32,corner:9,flare:3.5},C={wing:78,height:40,corner:17,flare:8},qe=44,Me=46*s,We=.88,ie=({at:[e,t,n,o]})=>[(e+n)/2,(t+o)/2],$e=[1226*s,604*s],je=[612*s,74*s],Oe=[ie(b.settings)[0]+3*s,ie(b.settings)[1]+1*s],O=[b.picked.at[0]+(b.picked.at[2]-b.picked.at[0])*.745,b.picked.at[1]+(b.picked.at[3]-b.picked.at[1])*.38],se=ie(b.settings),Ke=Math.hypot(Math.max(O[0],ae[0]-O[0]),Math.max(O[1],ae[1]-O[1])),a={open:[.06,.135],wave:[.085,.13],waveOut:[.29,.304],click:[.301,.322],clickOut:[.795,.808],check:[.805,.828],settle:[.86,.94],toDock:[.316,.404],agent:[.312,.326],agentOut:[.716,.738],tagOpen:[.322,.338],tagOpenOut:[.545,.56],tagPick:[.565,.581],ring:.034,press:[.412,.417],release:[.427,.436],front:.44,window:[.424,.545],toDark:[.553,.662],pick:[.676,.681],turn:[.688,.805]},I=e=>Math.min(1,Math.max(0,e)),D=(e,t)=>I((t-e[0])/(e[1]-e[0])),W=e=>e*e*(3-2*e),U=(e,t,n)=>e+(t-e)*n,Ce=e=>e*e*e*(10+e*(6*e-15)),Ue=e=>1+2.1*(e-1)**3+1.1*(e-1)**2,v=(e,t)=>W(D(e,t)),re=(e,t)=>Math.exp(-(((t-e)/.008)**2)),T={pointer:$e,agent:{at:[0,0],show:0,scale:1,open:0,pick:0,ring:0},island:{},night:{x:O[0],y:O[1],radius:-1,rim:1,glass:0},press:0,front:0,window:0,picked:0},He=(e,t)=>t>e&&t<e+a.ring?(t-e)/a.ring:0;function ze(e,t,n,o){let i=t[0]-e[0],u=t[1]-e[1],p=4*o*(1-o)*n;T.agent.at[0]=e[0]+i*o-u*p,T.agent.at[1]=e[1]+u*o+i*p}function Ye(e){let t=T.agent;e<a.toDark[0]?ze(je,Oe,-.09,Ce(D(a.toDock,e))):ze(Oe,O,-.06,Ce(D(a.toDark,e)));let n=v(a.agentOut,e);t.show=v(a.agent,e)*(1-n),t.scale=U(.6,1,Ue(D(a.agent,e)))*(1-.18*Math.max(v(a.press,e)*(1-v(a.release,e)),re(a.pick[1],e))),t.open=v(a.tagOpen,e)*(1-v(a.tagOpenOut,e)),t.pick=v(a.tagPick,e)*(1-n),t.ring=Math.max(He(a.press[1],e),He(a.pick[1],e))}var _e=e=>Ue(D(a.open,e))*U(1,We,v(a.settle,e)),Pe=e=>B.width+2*C.wing*e,Ge=e=>U(B.height,C.height,e);function Qe(e){let t=_e(e),n=I(t),o=T.island;o.wing=C.wing*t,o.width=Pe(t),o.height=Ge(t),o.corner=U(B.corner,C.corner,n),o.flare=U(B.flare,C.flare,n),o.wave=v(a.wave,e)*(1-v(a.waveOut,e)),o.click=v(a.click,e)*(1-v(a.clickOut,e)),o.check=v(a.check,e),o.tap=re(a.press[1],e)+re(a.pick[0],e)}function Xe(e){let t=D(a.turn,e),n=T.night,o=U(t*t,W(t),.6)*(Ke+Me);n.radius=t>0?o:-1e4,n.rim=Math.max(1,Math.min(Me,o*.7)),n.glass=t>0?1-W(I((t-.6)/.4)):0}function Be(e){let t=D(a.turn,e);return W(I(t*1.12-.06))}var Ie=e=>e>a.wave[0]&&e<a.waveOut[1];function ce(e){return Ye(e),Qe(e),Xe(e),T.press=v(a.press,e)*(1-v(a.release,e)),T.front=e<a.front?0:1,T.window=D(a.window,e),T.picked=v(a.pick,e),T}var ne,Le=NaN;function Fe(e){if(e===Le)return ne;let t=_e(e),n=Pe(t),[o,i]=Ne,u=C.wing*(e<a.settle[0]?1:t);return Le=e,ne={left:.5-n/2/o,right:.5+n/2/o,bottom:Ge(t)/i,open:I(t),eyes:{u:.5-(B.width/2+u*.5-1)/o,v:C.height*.5/i,width:qe/o}},ne}var{panel:g,atlas:le,parts:Ze,marks:R,agent:P}=q,Je="(max-width: 820px)",H={left:158,right:1312,top:881,bottom:951,corner:25},$=1.42,j={open:[22,-24],pick:[22,32]},et=.8,tt=.42,ot=70,S={left:g[0]*.36,right:g[0]*.64,bottom:60*s},nt=[.55,.85,1,.8,.5],ue={blue:[.659,.785,1],orange:[1,.793,.697],green:[.73,.923,.76]};async function at(e,t){let n=await fetch(e);if(!n.ok)throw new Error(`Cannot load ${e}: ${n.status}`);let o={premultiplyAlpha:"premultiply",colorSpaceConversion:"none"};return t&&Object.assign(o,{resizeWidth:t[0],resizeHeight:t[1],resizeQuality:"high"}),createImageBitmap(await n.blob(),o)}function it(e,t,n){let o=new ge(t);return o.flipY=!1,o.colorSpace=X,o.generateMipmaps=n,o.minFilter=n?Q:Y,n&&(o.anisotropy=Math.min(8,e.capabilities.getMaxAnisotropy())),o.needsUpdate=!0,e.initTexture(o),t.close(),o}function rt(e,t){let n=.5+.5*Math.sin(e*2.9+1.3*Math.sin(e*1.7));for(let o=0;o<t.length;o++){let i=.5+.28*Math.sin(e*(8.1+o*1.37)+o*2.1)+.22*Math.sin(e*(13.3-o*.9)+o*4.4);t[o]=nt[o]*Math.min(1,.16+1.25*i*(.4+.6*n))}}var pe=(e=[1,1])=>new he(1,1,...e).translate(.5,.5,0),z=([e,t,n,o],[i,u])=>new M(e/i,t/u,n/i,o/u);function st(e){let t=new J,n=pe(),o={uPanel:{value:new F(...g)},uNight:{value:new M},uGlass:{value:0},uMarks:{value:e.marks}},i={uLight:{value:e.deskLight},uDark:{value:e.deskDark}},u={uLight:{value:e.partsLight},uDark:{value:e.partsDark}},p=0;function c(l,k,E,w,m=we,y=n){let G=new te({vertexShader:m,fragmentShader:E,transparent:!0,premultipliedAlpha:!0,depthTest:!1,depthWrite:!1,side:K,uniforms:{...o,uAt:{value:new M(...l)},uIn:{value:k},uShow:{value:1},uShade:{value:0},...w}}),L=new ee(y,G);return L.frustumCulled=!1,L.renderOrder=p++,t.add(L),{mesh:L,...G.uniforms}}function h(l,k,...E){let{at:w,in:[m,y]}=Ze[l];return c(w,z([m,y,m+w[2]-w[0],y+w[3]-w[1]],le),xe,{...u,...k},...E)}let f=[0,0,...g],d=[H.left,H.top,H.right,H.bottom].map(l=>l*s);d[1]=g[1]-(956-H.top)*s,d[3]=g[1]-(956-H.bottom)*s;let A={desk:c(f,z(f,g),Ee,i),finder:h("finder"),menus:h("menus"),window:h("window",{uDock:{value:new V(se[0],se[1]+6*s,34*s)},uOpen:{value:0}},ke,pe([16,64])),picked:h("picked"),dock:c(d,z(d,g),ye,{...i,uCorner:{value:H.corner*s}}),settings:h("settings"),island:c([S.left,0,S.right,S.bottom],new M,Re,{uBody:{value:new M},uShow:{value:new V},uMiddle:{value:new F},uClick:{value:z(R.click,R.size)},uCheck:{value:z(R.check,R.size)},uUnit:{value:s},uTap:{value:0},uLevels:{value:[0,0,0,0,0]},uBlue:{value:ue.blue},uOrange:{value:ue.orange},uGreen:{value:ue.green}}),pointer:c(f,z(R.pointer,R.size),Te),ring:c(f,new M(0,0,1,1),be,{uTip:{value:new F},uRing:{value:new V}}),...Object.fromEntries(["open","pick","arrow"].map(l=>[l,c(f,z(P[l].in,P.size),Ae,{uAgent:{value:e.agent}})]))};return{scene:t,shared:o,layers:A}}function _(e,t){e.uShow.value=t,e.mesh.visible=t>0}function ct({shared:e,layers:t},n){let{night:o,island:i,pointer:u}=n;e.uNight.value.set(o.x,o.y,o.radius,o.rim),e.uGlass.value=o.glass,_(t.finder,1-n.front),_(t.menus,n.front),t.settings.uShade.value=n.press*tt,t.window.uOpen.value=n.window*n.window*(3-2*n.window),_(t.window,Math.min(1,n.window*14)),_(t.picked,n.window<1?0:n.picked),_(t.dock,n.window>0&&n.window<1?et:0);let p=g[0]/2;t.island.uBody.value.set(i.width/2*s,i.height*s,i.corner*s,i.flare*s),t.island.uMiddle.value.set(p,p+((179+i.wing)/2-1)*s),t.island.uShow.value.set(i.wave,i.click,i.check),t.island.uTap.value=i.tap;let[c,h]=R.pointerSize,[f,d]=R.pointerHot,A=u[0]-f,l=u[1]-d;t.pointer.uAt.value.set(A,l,A+c,l+h),ut(t,n.agent)}function ut(e,{at:[t,n],show:o,scale:i,open:u,pick:p,ring:c}){let h=s*$*i,f=(A,{size:[l,k],edge:E},w,m,y)=>{A.uAt.value.set(t+(w-E)*h,n+(m-E)*h,t+(w-E+l)*h,n+(m-E+k)*h),_(A,y)};f(e.arrow,P.arrow,-.7,-.5,o),f(e.open,P.open,j.open[0],j.open[1]-14,o*u),f(e.pick,P.pick,j.pick[0],j.pick[1]-14,o*p);let d=40*s*$;e.ring.mesh.visible=c>0,e.ring.uAt.value.set(t-d,n-d,t+d,n+d),e.ring.uTip.value.set(t,n),e.ring.uRing.value.set((.2+.8*(1-(1-c)**2))*34*s*$,2.5*s*$,.9*(1-c))}function lt(e,[t,n]){let o=new Z(t,n,{depthBuffer:!1,colorSpace:X,minFilter:Y}),i=new Z(t,n,{depthBuffer:!1,colorSpace:ve,generateMipmaps:!0,minFilter:Q,anisotropy:Math.min(8,e.capabilities.getMaxAnisotropy())}),u=new te({vertexShader:Se,fragmentShader:De,depthTest:!1,depthWrite:!1,side:K,uniforms:{uPicture:{value:o.texture}}}),p=new ee(pe(),u),c=new J;return p.frustumCulled=!1,c.add(p),{plain:o,target:i,scene:c}}async function mt(e,{art:t="art/screen/",isSmall:n=matchMedia(Je).matches}={}){let o=n?.5:1,i=r=>n?r.map(x=>Math.round(x*o)):void 0,u=t.replace(/\/?$/,"/"),p={deskLight:["desk-light",g],deskDark:["desk-dark",g],partsLight:["parts-light",le],partsDark:["parts-dark",le],marks:["marks",R.size],agent:["agent",P.size]},c=Object.keys(p),h=await Promise.all(c.map(r=>at(`${u}${p[r][0]}.webp`,r==="marks"||r==="agent"?void 0:i(p[r][1])))),f=Object.fromEntries(c.map((r,x)=>[r,it(e,h[x],!r.startsWith("desk"))])),d=st(f),A=g.map(r=>r*o),{plain:l,target:k,scene:E}=lt(e,A),w=new fe,m=0,y=-1,G=-1;for(let{scissor:r}of[l,k])r.set(S.left*o,(g[1]-S.bottom)*o,(S.right-S.left)*o,S.bottom*o);function L(r){let x=e.getRenderTarget(),N=e.autoClear;l.scissorTest=k.scissorTest=r,e.autoClear=!1,e.setRenderTarget(l),e.render(d.scene,w),e.setRenderTarget(k),e.render(E,w),e.setRenderTarget(x),e.autoClear=N}return{texture:k.texture,set(r){m=Math.min(1,Math.max(0,r))},update(r,x=0){let N=Ie(m)&&Math.abs(x-G)>=1/ot;if(m===y&&!N)return!1;N&&(rt(x,d.layers.island.uLevels.value),G=x);let de=m===y;return de||ct(d,ce(m)),y=m,L(de),!0},island:Fe,pointer(r){let[x,N]=ce(r).agent.at;return{u:x/g[0],v:N/g[1]}},dark:Be,dispose(){for(let r of[l,k,...Object.values(f)])r.dispose();for(let{mesh:r}of Object.values(d.layers))r.geometry.dispose(),r.material.dispose()}}}export{mt as createScreen};
