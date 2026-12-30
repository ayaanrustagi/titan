import{A as ee,B as k,C as Ue,D as Ne,E as te,F as He,G as z,H as We,K as Ye,a as Re,d as _e,e as Fe,f as pe,g as me,h as he,i as Le,j as Be,k as Ge,l as Oe,m as Pe,n as ge,o as Q,p as A,q as Ce,r as De,s as ve,w as xe,x as I,y as ke,z as J}from"./app-D3WCIM7B.js";var S={width:304.1,depth:215,corner:11},oe=.8,h={bottom:oe,top:oe+7.4,rear:-2.85,front:212.15},re={bevel:.48,bottomInset:4.8,bottomRise:3.9},ne=h.top-2.6,Xe=.25,y={face:2.6+Xe,back:2.6+Xe+3.65,rear:h.rear,front:h.front},ae={bevel:.3,rim:.72,backInset:2.7,backRise:2.2},Y={inner:1.4,height:.14},x={width:289.6,height:188.3,top:y.front-7.25,corner:5.6},X=x.top-x.height-8.7,$=y.face+.02,_=19,b={gap:2.5,corner:1.5,bevel:.28,top:h.top-.18,bottom:h.top-1.35},R={columns:14.5,rows:6,border:.75},g={width:R.columns*_+R.border*2,depth:R.rows*_+R.border*2,rear:h.rear+9.9,corner:2.6,floor:h.top-1.7},M={width:120,depth:79,gap:.24,corner:4.2,front:h.front-5.6,tone:.9},G={width:55,flare:4.4,depth:3,height:2.7};function B(e,t=!1){let r=e[0].index!==null,o=new Set(Object.keys(e[0].attributes)),n=new Set(Object.keys(e[0].morphAttributes)),a={},c={},l=e[0].morphTargetsRelative,s=new ee;s.morphTargetsRelative=l;let d=0;for(let i=0;i<e.length;++i){let f=e[i],m=0,p=0;if(r!==(f.index!==null))return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed with geometry at index "+i+". All geometries must have compatible attributes; make sure index attribute exists among all geometries, or in none of them."),null;for(let u in f.attributes){if(!o.has(u))return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed with geometry at index "+i+'. All geometries must have compatible attributes; make sure "'+u+'" attribute exists among all geometries, or in none of them.'),null;a[u]===void 0&&(a[u]=[]),a[u].push(f.attributes[u]),m++}if(m!==o.size)return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed with geometry at index "+i+". Make sure all geometries have the same number of attributes."),null;if(l!==f.morphTargetsRelative)return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed with geometry at index "+i+". .morphTargetsRelative must be consistent throughout all geometries."),null;for(let u in f.morphAttributes){if(!n.has(u))return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed with geometry at index "+i+".  .morphAttributes must be consistent throughout all geometries."),null;if(f.morphAttributes[u].length!==e[0].morphAttributes[u].length)return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed with geometry at index "+i+'. All geometries must have the same number of morph targets for the "'+u+'" morph attribute.'),null;c[u]===void 0&&(c[u]=[]),c[u].push(f.morphAttributes[u]),p++}if(p!==n.size)return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed with geometry at index "+i+". Make sure all geometries have the same number of morph attributes."),null;if(t){let u;if(r)u=f.index.count;else if(f.attributes.position!==void 0)u=f.attributes.position.count;else return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed with geometry at index "+i+". The geometry must have either an index or a position attribute"),null;s.addGroup(d,u,i),d+=u}}if(r){let i=0,f=[];for(let m=0;m<e.length;++m){let p=e[m].index;for(let u=0;u<p.count;++u)f.push(p.getX(u)+i);i+=e[m].attributes.position.count}s.setIndex(f)}for(let i in a){let f=$e(a[i]);if(!f)return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed while trying to merge the "+i+" attribute."),null;s.setAttribute(i,f)}for(let i in c){let f=c[i][0].length;if(f!==0){s.morphAttributes=s.morphAttributes||{},s.morphAttributes[i]=[];for(let m=0;m<f;++m){let p=[];for(let v=0;v<c[i].length;++v)p.push(c[i][v][m]);let u=$e(p);if(!u)return console.error("THREE.BufferGeometryUtils: .mergeGeometries() failed while trying to merge the "+i+" morphAttribute."),null;s.morphAttributes[i].push(u)}}}return s}function $e(e){let t,r,o,n=-1,a=0;for(let d=0;d<e.length;++d){let i=e[d];if(t===void 0&&(t=i.array.constructor),t!==i.array.constructor)return console.error("THREE.BufferGeometryUtils: .mergeAttributes() failed. BufferAttribute.array must be of consistent array types across matching attributes."),null;if(r===void 0&&(r=i.itemSize),r!==i.itemSize)return console.error("THREE.BufferGeometryUtils: .mergeAttributes() failed. BufferAttribute.itemSize must be consistent across matching attributes."),null;if(o===void 0&&(o=i.normalized),o!==i.normalized)return console.error("THREE.BufferGeometryUtils: .mergeAttributes() failed. BufferAttribute.normalized must be consistent across matching attributes."),null;let f=i.isInterleavedBufferAttribute?Ge:i.gpuType;if(n===-1&&(n=f),n!==f)return console.error("THREE.BufferGeometryUtils: .mergeAttributes() failed. BufferAttribute.gpuType must be consistent across matching attributes."),null;a+=i.count*r}let c=new t(a),l=new J(c,r,o),s=0;for(let d=0;d<e.length;++d){let i=e[d];if(i.isInterleavedBufferAttribute){let f=s/r;for(let m=0,p=i.count;m<p;m++)for(let u=0;u<r;u++){let v=i.getComponent(m,u);l.setComponent(m+f,u,v)}}else c.set(i.array,s);s+=i.count*r}return n!==void 0&&(l.gpuType=n),l}var kt=new Float64Array(1),or=new Int32Array(kt.buffer);function Ve(e){let t=.6599999999999999;return e<.34?e*e/(2*.34)/t:e>1-.34?1-(1-e)*(1-e)/(2*.34)/t:(e-.34/2)/t}function Ut(e){let t=[{x:0,z:0,angle:0}],r=0,o=0;for(let n=0;n<e*24;n+=1){let a=Ve((n+.5)/(e*24))*Math.PI/2;r-=Math.sin(a),o+=Math.cos(a),(n+1)%24===0&&t.push({x:r,z:o,angle:Ve((n+1)/(e*24))*Math.PI/2})}return t.map(n=>({x:n.x/o,z:n.z/o-1,angle:n.angle}))}function F({width:e,depth:t,corner:r,centerZ:o=0,steps:n=9,frontStops:a=[]}){let c=r*1.22,l=Ut(n);return[[1,1],[-1,1],[-1,-1],[1,-1]].flatMap(([d,i],f)=>{let m=Math.round(Math.cos(f*Math.PI/2)),p=Math.round(Math.sin(f*Math.PI/2)),u=l.map(w=>({x:d*e/2+(w.x*m-w.z*p)*c,z:o+i*t/2+(w.x*p+w.z*m)*c,nx:Math.cos(w.angle+f*Math.PI/2),nz:Math.sin(w.angle+f*Math.PI/2)}));if(f!==0)return u;let v=a.map(w=>({x:w,z:o+t/2,nx:0,nz:1}));return[...u,...v]})}var O=(e,t)=>({x:e.x-e.nx*t,z:e.z-e.nz*t});function qe(e,t,r){let o=e.map(a=>O(a,r)).filter(a=>a.x>0),n=0;return o.forEach((a,c)=>{let l=o[(c+1)%o.length];(a.z-t)*(l.z-t)>0||a.z===l.z||(n=Math.max(n,a.x+(l.x-a.x)*(t-a.z)/(l.z-a.z)))}),n}function T(e,t){let r=e.map(l=>t(l).map(s=>{let d=s.at??l,i=({out:f,up:m})=>[d.nx*f,m,d.nz*f];return{...O(d,s.in),y:s.y,shade:s.shade??1,normal:s.out===void 0?null:i(s),bend:s.bend&&[-d.nx*s.bend.in,s.bend.y,-d.nz*s.bend.in,s.bend.size],mid:s.mid&&[...i(s.mid),s.mid.shade]}})),o=r[0].length,n=r.length,a=r.flat(),c=[];for(let l=0;l<n;l+=1){let s=l*o,d=(l+1)%n*o;for(let i=0;i<o-1;i+=1)c.push(s+i,d+i,s+i+1,d+i,d+i+1,s+i+1)}return ye(a,c)}var Ke=[0,0,0,0],ie=(e,t,r)=>new J(new Float32Array(e.flatMap(r)),t);function ye(e,t){let r=new ee;return r.setAttribute("position",ie(e,3,o=>[o.x,o.y,o.z])),r.setAttribute("shade",ie(e,1,o=>o.shade??1)),r.setAttribute("bend",ie(e,4,o=>o.bend??Ke)),r.setAttribute("mid",ie(e,4,o=>o.mid??Ke)),r.setIndex(t),r.computeVertexNormals(),e.forEach((o,n)=>{o.normal&&r.attributes.normal.setXYZ(n,...o.normal)}),r}var Ze=e=>e.map(t=>new Q(t.x,t.z));function E(e,t,{holes:r=[],down:o=!1,shade:n=1}={}){let a=[e,...r].flat().map(l=>({x:l.x,y:t,z:l.z,shade:n,bend:l.bend})),c=Ne.triangulateShape(Ze(e),r.map(Ze));return ye(a,c.flatMap(([l,s,d])=>{let[i,f,m]=[a[l],a[s],a[d]];return(f.z-i.z)*(m.x-i.x)-(f.x-i.x)*(m.z-i.z)>0!==o?[l,s,d]:[l,d,s]}))}function je(e,t=1){let r=e.flatMap(n=>[{x:-n.half,y:n.y,z:n.z,shade:t},{x:n.half,y:n.y,z:n.z,shade:t}]),o=e.slice(1).flatMap((n,a)=>{let c=a*2;return[c,c+2,c+1,c+1,c+2,c+3]});return ye(r,o)}var Qe=Math.PI/2,we=(e,t)=>({out:e/Math.hypot(e,t),up:t/Math.hypot(e,t)});function Je(e,t,r,{from:o=0,steps:n=3}={}){return Array.from({length:n+1},(a,c)=>{let l=c/n*Qe;return{in:o+e*(1-Math.sin(l)),y:r-t*(1-Math.cos(l)),...we(Math.sin(l)*t,Math.cos(l)*e)}})}function et(e,t,r,o=3){return Array.from({length:o+1},(n,a)=>{let c=a/o*Qe;return{in:e*(1-Math.cos(c)),y:r+t*(1-Math.sin(c)),...we(Math.cos(c)*t,-Math.sin(c)*e)}})}var L=({out:e,up:t})=>we(e,t);function P(e,t,r,o,{steps:n=3,shade:a=()=>1,line:c,at:l}={}){let s=L({out:L(r).out+L(o).out,up:L(r).up+L(o).up}),d=f=>{let m=(1-f)**2,p=f**2,u={in:r.in*m+o.in*p,y:r.y*m+o.y*p,size:t};return{in:e.in+u.in*t,y:e.y+u.y*t,bend:u,at:l}};return{rows:Array.from({length:n+1},(f,m)=>{let p=m/n,u=L({out:r.out*(1-p)+o.out*p,up:r.up*(1-p)+o.up*p});return{...d(p),...u,shade:a(u),mid:{...s,shade:c??a(s)}}}),before:{...d(0),...L(r),shade:a(L(r))},after:{...d(1),...L(o),shade:a(L(o))}}}var V={in:1,y:0,out:0,up:1},U={in:0,y:-1,out:1,up:0},q=(e,t,r=0)=>({...O(e,r+t),bend:[-e.nx*Math.sign(t),0,-e.nz*Math.sign(t),Math.abs(t)]});function tt(e,t,r){let{rows:o}=P({in:0,y:t},e,{...U,out:-1},{...V,in:-1},{shade:r});return o}var se=.26,ot=6,Nt=[.8,.66],Ht=.53,st=1.3,Z=.12,rt=18,Ae=[3,1.3],Wt=1.9,Yt=.2,Xt=.6,lt=.02,$t=5.75,H=h.top,ct=(h.rear+h.front)/2,le=F({width:g.width,depth:g.depth,corner:g.corner,centerZ:g.rear+g.depth/2,steps:6});function Vt(e){let{width:t,flare:r}=G,o=Math.max(0,(t/2-Math.abs(e))/r),n=Math.min(1,o<Z?o*o/(2*Z):o-Z/2),a=Math.min(1,o/Z);return{amount:1-(1-n)**3,slope:-Math.sign(e)*3*(1-n)**2*a/r}}function qt(){let e=Array.from({length:rt},(t,r)=>G.width/2-G.flare*(1+Z/2)*(r/(rt-1))**1.7);return[...e,...e.slice().reverse().map(t=>-t)]}function ut(e){if(e.nz<.999)return{...e,amount:0};let{amount:t,slope:r}=Vt(e.x),o=G.depth*r,n=Math.hypot(o,1);return{x:e.x,z:e.z-G.depth*t,nx:o/n,nz:1/n,amount:t}}var nt=(e,t,r,o)=>e*(1-o)**2+2*t*o*(1-o)+r*o*o,at=(e,t)=>({in:-Math.cos(e)*t,y:-Math.sin(e)*t,out:Math.sin(e),up:Math.cos(e)}),it=({in:e,y:t,bend:r,at:o})=>({in:e,y:t,bend:r,at:o,shade:st});function Kt(e){let t=ut(e),{amount:r}=t,{bevel:o,bottomInset:n,bottomRise:a}=re,[c,l]=Nt,s=at(c+(Math.PI/2-c)*(1-r),1),d=P({in:0,y:H},o,V,s,{at:t,line:Ae[0]+(Ae[1]-Ae[0])*r,shade:({out:v,up:w})=>1+Xt*v*w*2}),i={in:G.depth*r+s.in*o,y:H+s.y*o},f={in:0,y:H-o-(G.height-o)*r},m=Array.from({length:ot+1},(v,w)=>{let D=w/ot;return{in:nt(i.in,i.in*Ht,f.in,D),y:nt(i.y,(i.y+f.y)/2,f.y,D),shade:st}}),p=P(f,Yt*r,at(l,-1),U,{line:Wt}),u=[it(d.after),...m.slice(1,-1),it(p.before),...p.rows,p.after];return[...d.rows,...r>0?u:u.map(()=>d.after),...et(n,a,h.bottom,8)]}var Se=F({width:S.width,depth:S.depth,corner:S.corner,centerZ:ct,steps:16,frontStops:qt()}),ft=(e,t)=>e.map(r=>O(r,t));function be(){let e=E(ft(Se,re.bottomInset),h.bottom,{down:!0});return B([T(Se,Kt),e])}function dt(){let e=Se.map(r=>q(ut(r),re.bevel)),t=[le.map(r=>q(r,-se))];return B([be(),E(e,H,{holes:t}),T(le,()=>tt(se,H))])}function pt(){let e=[{in:0,y:g.floor,shade:.5},{in:0,y:H-se,shade:.5,bend:{in:0,y:-1,size:se}}];return[T(le,()=>e),E(ft(le,0),g.floor,{shade:.5}),...Zt(),...jt(),Qt()]}function K(e,t,r,o,{proud:n=lt,shade:a=.12}={}){let c=F({width:o,depth:r,corner:o/2/1.02,steps:5}),l=E(c.map(s=>({x:s.x,z:s.z})),0,{shade:a});return l.rotateZ(-e*Math.PI/2),l.translate(e*(S.width/2+n),$t,t)}function Zt(){let e={proud:lt*2,shade:1.6},t=[38,51].flatMap(o=>[K(-1,o,8.9,2.9),K(-1,o,6.4,.7,e)]),r=[K(-1,21.5,14.4,2.9),K(-1,21.5,9.6,.9,e)];return[...t,...r,K(1,21.5,3.1,3.1)]}function jt(){return[[-1,-1],[1,-1],[1,1],[-1,1]].map(([e,t])=>{let r=F({width:15,depth:15,corner:6.1,steps:4});return T(r,()=>[{in:0,y:oe,shade:.3},{in:.6,y:0,shade:.3}]).translate(e*128,0,ct+t*84)})}function Qt(){let o=F({width:264,depth:3.8,corner:.8,steps:1}),n=Array.from({length:12},(a,c)=>{let l=c/11*Math.PI;return{in:1.9*(1-Math.sin(l))*.98,y:ne+1.9*Math.cos(l),shade:.4}});return T(o,()=>n).translate(0,0,-.9)}var mt=[[["esc",1.5],["f1",1],["f2",1],["f3",1],["f4",1],["f5",1],["f6",1],["f7",1],["f8",1],["f9",1],["f10",1],["f11",1],["f12",1],["touch",1]],[["~`",1],["!1",1],["@2",1],["#3",1],["$4",1],["%5",1],["^6",1],["&7",1],["*8",1],["(9",1],[")0",1],["_-",1],["+=",1],["delete",1.5]],[["tab",1.5],["Q",1],["W",1],["E",1],["R",1],["T",1],["Y",1],["U",1],["I",1],["O",1],["P",1],["{[",1],["}]",1],["|\\",1]],[["caps lock",1.75],["A",1],["S",1],["D",1],["F",1],["G",1],["H",1],["J",1],["K",1],["L",1],[":;",1],[`"'`,1],["return",1.75]],[["shift",2.25],["Z",1],["X",1],["C",1],["V",1],["B",1],["N",1],["M",1],["<,",1],[">.",1],["?/",1],["shift right",2.25]],[["fn",1],["control",1],["option",1],["command",1.25],["space",5],["command right",1.25],["option right",1],["left",1],["up down",1],["right",1]]];var Jt=-g.width/2+R.border,eo=g.rear+R.border,to={left:["low"],right:["low"],"up down":["high","low"]};function oo(){return mt.flatMap((e,t)=>{let r=0;return e.flatMap(([o,n])=>{let a=Jt+(r+n/2)*_,c=n*_-b.gap,l=eo+(t+.5)*_,s=_-b.gap;r+=n;let d=to[o];if(!d)return[{x:a,z:l,width:c,depth:s}];let i=s/2-.25;return d.map(f=>({x:a,z:l+(f==="low"?1:-1)*(s-i)/2,width:c,depth:i}))})})}function ro({x:e,z:t,width:r,depth:o}){let n=F({width:r,depth:o,corner:b.corner,centerZ:t,steps:4}).map(s=>({...s,x:s.x+e})),{rows:a,after:c}=P({in:0,y:b.top},b.bevel,V,U),l=[...a,c,{in:0,y:b.bottom,shade:.25,out:1,up:0}];return[E(n.map(s=>q(s,b.bevel)),b.top),T(n,()=>l)]}var ht=()=>B([...oo().flatMap(ro),...pt()]);var gt=[[[.0063,-.2127],[-.0151,-.216],[-.0397,-.2243],[-.0668,-.2349],[-.0961,-.2455],[-.1268,-.2533],[-.1587,-.256],[-.2005,-.2516],[-.2403,-.2399],[-.2775,-.2214],[-.3112,-.1966],[-.3408,-.1661],[-.3654,-.1304],[-.3973,-.0486],[-.4073,.0406],[-.3991,.1322],[-.3763,.2214],[-.3428,.3034],[-.3021,.3733],[-.2803,.4039],[-.257,.4336],[-.232,.4602],[-.205,.4815],[-.1758,.4955],[-.1441,.5],[-.1153,.496],[-.0905,.4881],[-.0672,.4784],[-.0427,.4689],[-.0146,.4617],[.0199,.4588],[.0539,.4619],[.0817,.4694],[.1058,.4792],[.1292,.4888],[.1547,.496],[.1849,.4983],[.217,.4931],[.2456,.4796],[.2714,.4594],[.295,.4343],[.317,.4058],[.338,.3755],[.3598,.3408],[.3772,.3082],[.3903,.2794],[.3996,.2561],[.4051,.2402],[.4073,.2332],[.3969,.2286],[.3721,.2142],[.3402,.1886],[.3083,.1505],[.2835,.0984],[.2731,.0308],[.2804,-.027],[.2996,-.0741],[.325,-.1106],[.3509,-.1368],[.3715,-.1529],[.3813,-.1591],[.3493,-.1965],[.3145,-.223],[.2795,-.2405],[.2468,-.2508],[.2189,-.2561],[.1984,-.2581],[.158,-.257],[.1202,-.2492],[.0857,-.2379],[.0549,-.2259],[.0283,-.2165]],[[.1471,-.3404],[.1636,-.3628],[.1776,-.3875],[.1886,-.4141],[.1962,-.442],[.1998,-.4708],[.199,-.5],[.1731,-.4966],[.1465,-.4888],[.1201,-.4771],[.0949,-.4622],[.0718,-.4444],[.0518,-.4243],[.0361,-.4038],[.0219,-.3803],[.0103,-.3544],[.0019,-.3268],[-.0022,-.2983],[-.0013,-.2695],[.0267,-.2703],[.0542,-.2766],[.0806,-.2875],[.1054,-.3023],[.1277,-.3202],[.147,-.3404]]];var xt=14,no=y.rear+.9,ao=1.5,yt=.18,io=.012,wt=.9,so={in:1,y:0,out:0,up:-1},Ee=(y.rear+y.front)/2,ce=F({width:S.width,depth:y.front-y.rear,corner:S.corner,centerZ:Ee,steps:22}),Me=e=>ce.map(t=>O(t,e));function At(){let{bevel:e,rim:t,backInset:r,backRise:o}=ae,{rows:n,before:a,after:c}=P({in:0,y:y.face},e,{...U,y:1},so,{shade:({up:s})=>1-wt*s}),l=[...Je(r,o,y.back,{steps:7}),a,...n,c,{in:t+.1,y:y.face,shade:1+wt,out:0,up:-1}];return B([T(ce,()=>l),E(Me(r),y.back)])}function lo(){let{inner:e,height:t}=Y,{rim:r}=ae,o=(r+e)/2,n=(e-r)/2,a=Array.from({length:6},(c,l)=>{let s=l/5*Math.PI;return{in:o-n*Math.cos(s),y:y.face-t*Math.sin(s)}});return T(ce,()=>a)}function co(){let e=Array.from({length:xt},(t,r)=>{let o=r/(xt-1),n=X-yt+(no-X+yt)*o;return{half:qe(ce,n,Y.inner),y:y.face+.12+ao*o**3,z:n}});return je(e)}function St(){let e=E(Me(ae.rim),y.face+.3,{down:!0,shade:.02});return B([lo(),co(),e])}function bt(){let e=Me(Y.inner-.1).filter(o=>o.z>Ee),t=S.width/2-Y.inner+.1,r=[{x:-t,z:X},{x:t,z:X}];return E([...e,...r],$,{down:!0})}function Et(){return B(gt.map(e=>E(e.map(([t,r])=>({x:-t*43,z:Ee-r*43})),y.back+io)))}var ue=`
uniform vec3 uGlow;                 // light leaving the display
uniform vec3 uScreenC, uScreenX, uScreenY, uScreenN;   // centre, half axes, facing direction (world)
uniform vec2 uScreenInv;            // 1 / squared half lengths

float knee(float x) { return x / sqrt(1.0 + x * x); }
float slab(float at, float width) { return 0.5 * (knee((at + 1.0) / width) - knee((at - 1.0) / width)); }

// Where a mirrored ray lands on the display's plane: xy in half sizes, z the spread per unit of roughness.
vec3 landing(vec3 from, vec3 ray) {
  float facing = -dot(ray, uScreenN), away = dot(from - uScreenC, uScreenN);
  float reach = max(away, 0.0) / max(facing, 0.015);
  vec3 hit = from + ray * reach - uScreenC;
  return vec3(dot(hit, uScreenX), dot(hit, uScreenY), facing > 0.0 && away > 0.0 ? reach : 1e6) * vec3(uScreenInv, 1.0);
}

// Share of a blurred mirror ray that falls inside a rectangle \`grow\` times the display.
float seen(vec3 land, float rough, vec2 grow) {
  vec2 blur = max(land.z * rough * sqrt(uScreenInv), 0.004) / grow;
  return slab(land.x / grow.x, blur.x) * slab(land.y / grow.y, blur.y);
}

vec3 arcTo(vec3 a, vec3 b) {
  float c = clamp(dot(a, b), -0.9999, 0.9999);
  return cross(a, b) * (acos(c) / sqrt(1.0 - c * c));
}

// Exact light of a glowing rectangle on a matte surface.
float bathed(vec3 at, vec3 n) {
  vec3 to = uScreenC - at;
  vec3 a = normalize(to - uScreenX - uScreenY), b = normalize(to + uScreenX - uScreenY);
  vec3 c = normalize(to + uScreenX + uScreenY), d = normalize(to - uScreenX + uScreenY);
  float front = step(0.0, dot(at - uScreenC, uScreenN));
  return front * max(0.0, dot(arcTo(a, b) + arcTo(b, c) + arcTo(c, d) + arcTo(d, a), n)) / 6.2832;
}`,W=`
vec3 filmCurve(vec3 x) {
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
float dither(vec2 p) { return (fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0; }`,Te=`
attribute vec4 bend;
uniform float uPixel;               // millimetres in a pixel, for each unit of distance
const float LINE = 1.7, MOST = 2.4;
vec3 bevelled(out float far) {
  float pixel = -(modelViewMatrix * vec4(position, 1.0)).z * uPixel;
  far = 1.0 - smoothstep(3.0, 8.0, bend.w / pixel);
  return position + bend.xyz * (clamp(pixel * LINE, bend.w, bend.w * MOST) - bend.w);
}`;var Ie=256,uo=.62,Mt={x:g.width/2-R.border-_/2,z:g.rear+R.border+_/2};function Tt(){let e=7,t=()=>(e=e*16807%2147483647,e/2147483647),r=Uint8Array.from({length:Ie**2},()=>128+(t()+t()+t()-1.5)*85),o=new Ue(r,Ie,Ie,Oe);return o.wrapS=he,o.wrapT=he,o.magFilter=Le,o.minFilter=Be,o.generateMipmaps=!0,o.anisotropy=4,o.needsUpdate=!0,o}var fo=`
attribute float shade;
attribute vec4 mid;
centroid varying vec3 vWorld, vTurn, vLocal, vFlat;
centroid varying float vShade;
varying vec2 vPlan;
${Te}
void main() {
  float far;
  vec3 placed = bevelled(far), n = mid.w > 0.0 ? normalize(mix(normal, mid.xyz, far)) : normal;
  vec4 world = modelMatrix * vec4(placed, 1.0);
  vWorld = world.xyz;
  vTurn = mat3(modelMatrix) * n;
  vLocal = placed;
  vPlan = placed.xz;
  vFlat = n;
  vShade = mid.w > 0.0 ? mix(shade, mid.w, far) : shade;
  gl_Position = projectionMatrix * viewMatrix * world;
}`,po=`
uniform sampler2D uLegends;
uniform float uBacklight;
const float TAPS = 5.0;
const vec2 WELL_AT = vec2(${(-g.width/2).toFixed(3)}, ${g.rear.toFixed(3)}), WELL_SIZE = vec2(${g.width.toFixed(3)}, ${g.depth.toFixed(3)});

// Edges are cut first and averaged afterwards, so thin strokes survive a flat viewing angle.
float inkAt(vec2 at) {
  vec2 across = dFdx(at), down = dFdy(at);
  vec2 far = dot(across, across) > dot(down, down) ? across : down;
  vec2 near = dot(across, across) > dot(down, down) ? down : across;
  float width = clamp(length(near * WELL_SIZE) * 0.6, 0.015, 0.4), sum = 0.0;
  for (float i = 0.0; i < TAPS; i += 1.0) {
    vec2 tap = at + far * ((i + 0.5) / TAPS - 0.5);
    float field = (textureGrad(uLegends, tap, near * 0.5, far / TAPS * 0.7).r - 0.502) * ${(.42*2).toFixed(2)};
    sum += smoothstep(-width, width, field);
  }
  return sum / TAPS;
}

vec3 keyLight(vec3 p, vec3 n) {
  vec2 at = (vPlan - WELL_AT) / WELL_SIZE;
  float ink = inkAt(vec2(at.x, 1.0 - at.y)) * step(0.9, n.y) * step(${(b.top-.05).toFixed(3)}, p.y);
  float inWell = step(0.0, at.x) * step(at.x, 1.0) * step(0.0, at.y) * step(at.y, 1.0);
  float leak = inWell * (1.0 - smoothstep(${g.floor.toFixed(3)}, ${b.top.toFixed(3)}, p.y));
  return vec3(0.96, 0.98, 1.0) * uBacklight * (ink + leak * 0.03);
}
float touchRing(vec3 p) {
  float r = length(vPlan - vec2(${Mt.x.toFixed(3)}, ${Mt.z.toFixed(3)}));
  return 1.0 + hairline(r, 6.05, 0.45, max(fwidth(r), 1e-4)) * 1.6 * step(${(h.top-1).toFixed(2)}, p.y);
}`,mo=`
${ue}
${W}
uniform samplerCube uStudio;
uniform sampler2D uGrain;
uniform vec3 uTint, uMatte, uMirror;
uniform mat3 uToStudio;
uniform float uRough, uGrainAmount, uExposure, uOpacity, uGloss;
centroid varying vec3 vWorld, vTurn, vLocal, vFlat;
centroid varying float vShade;
varying vec2 vPlan;                 // not centroid: its slopes must stay even across triangles
// Exact share of a pixel covered by a line, however thin it gets.
float hairline(float d, float middle, float width, float pixel) {
  vec2 ends = clamp((d - middle + width * vec2(0.5, -0.5)) / pixel + 0.5, 0.0, 1.0);
  return ends.x - ends.y;
}
#ifdef KEYS
${po}
#endif

// The studio as seen through a surface of this roughness (three's own mip layout).
vec3 studio(vec3 ray, float rough) {
  return textureLod(uStudio, uToStudio * ray * uMirror, STUDIO_MAX_LOD * rough * (2.0 - rough)).rgb;
}

const vec2 SHUT = vec2(0.985, 0.9998);   // cosines: starts at 10 degrees of lid, done at 1
#ifdef TRACKPAD
const vec2 PAD_AT = vec2(0.0, ${(M.front-M.depth/2).toFixed(3)}), PAD_HALF = vec2(${(M.width/2).toFixed(2)}, ${(M.depth/2).toFixed(2)});
float padEdge(vec2 p) {
  vec2 q = abs(p - PAD_AT) - PAD_HALF + ${(M.corner*1.2).toFixed(3)}, m = max(q, 0.0);
  return min(max(q.x, q.y), 0.0) + pow(pow(m.x, 2.5) + pow(m.y, 2.5), 0.4) - ${(M.corner*1.2).toFixed(3)};
}
#endif

float grainAt(vec3 p, vec3 n) {
  vec3 a = abs(n);
  vec2 at = a.y > 0.6 ? p.xz : (a.x > a.z ? p.zy : p.xy);
  float wideFace = smoothstep(0.94, 0.995, max(a.x, max(a.y, a.z)));
  return (texture2D(uGrain, at * 0.037).r + texture2D(uGrain, at.yx * 0.089 + 0.37).r - 1.0) * wideFace;
}

// Split-sum environment response, after Karis.
vec2 response(float rough, float facing) {
  vec4 r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
  float a = min(r.x * r.x, exp2(-9.28 * facing)) * r.x + r.y;
  return vec2(-1.04, 1.04) * a + r.zw;
}

void main() {
  vec3 n = normalize(vTurn) * (gl_FrontFacing ? 1.0 : -1.0), toEye = normalize(cameraPosition - vWorld);
  float grain = grainAt(vLocal, vFlat), rough = clamp(uRough + grain * uGrainAmount, 0.05, 1.0);
  vec3 ray = reflect(-toEye, n);
  vec2 split = response(rough, clamp(dot(n, toEye), 0.0, 1.0));
  vec3 mirrored = studio(normalize(mix(ray, n, pow(rough, 4.0))), rough);
  vec3 matte = uMatte * studio(n, 1.0);
  #ifdef FACES_SCREEN
    vec3 land = landing(vWorld, ray);
    float lid = seen(land, rough, vec2(1.05, 1.14));
    mirrored = mirrored * (1.0 - lid) + uGlow * ${uo} * seen(land, rough, vec2(1.0));
    matte += uMatte * uGlow * bathed(vWorld, n);
  #endif
  vec3 light = mirrored * (uTint * split.x + split.y * uGloss) * (1.0 + grain * uGrainAmount * 2.0) + matte;
  light *= vShade;
  #ifdef FACES_SCREEN
    // A shut lid leaves no light on what faces it.
    light *= 1.0 - smoothstep(SHUT.x, SHUT.y, -(uToStudio * uScreenN).y) * smoothstep(0.1, 0.5, vFlat.y);
  #endif
  #ifdef TRACKPAD
    if (vFlat.y > 0.99) {
      float d = padEdge(vPlan), pixel = max(fwidth(d), 1e-4);
      float lip = hairline(d, ${(M.gap/2+.09).toFixed(3)}, 0.18, pixel) + 0.6 * hairline(d, ${(-M.gap/2-.07).toFixed(3)}, 0.14, pixel);
      light *= mix(1.0, ${M.tone.toFixed(2)}, clamp(0.5 - d / pixel, 0.0, 1.0)) + lip * 0.55;
      light *= 1.0 - 0.86 * hairline(d, 0.0, ${M.gap.toFixed(3)}, pixel);
    }
  #endif
  #ifdef KEYS
    light = light * touchRing(vLocal) + keyLight(vLocal, vFlat);
  #endif
  float opacity = uOpacity;
  #ifdef MIRROR_FADE
    float height = clamp(vLocal.y / MIRROR_HEIGHT, 0.0, 1.0);
    light *= (1.0 - height) * (1.0 - height) * MIRROR_STRENGTH * uOpacity;
    opacity = 0.0;
  #endif
  gl_FragColor = vec4(filmCurve(light * uExposure), opacity);
  #include <colorspace_fragment>
  gl_FragColor.rgb += dither(gl_FragCoord.xy);
}`;function It(e,t,{tint:r,matte:o,rough:n,grain:a=0,gloss:c=1,defines:l={},uniforms:s={},mirror:d=[1,1,1],...i}){return new z({vertexShader:fo,fragmentShader:mo,defines:{STUDIO_MAX_LOD:(t.texture.mipmaps.length-1).toFixed(1),...l},uniforms:{...e,uStudio:{value:t.texture},uTint:{value:new I(...r)},uMatte:{value:new I(...o??[0,0,0])},uMirror:{value:d},uRough:{value:n},uGrainAmount:{value:a},uGloss:{value:c},...s},transparent:!0,toneMapped:!1,...i})}var zt=e=>new z({vertexShader:`${Te} void main() { float far; gl_Position = projectionMatrix * modelViewMatrix * vec4(bevelled(far), 1.0); }`,fragmentShader:"void main() { gl_FragColor = vec4(0.0); }",uniforms:{uPixel:e.uPixel},colorWrite:!1,transparent:!0,polygonOffset:!0,polygonOffsetFactor:1,polygonOffsetUnits:2});var ho=x.top-x.height/2,go=`
centroid varying vec3 vWorld, vTurn;
centroid varying vec2 vAt;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  vTurn = mat3(modelMatrix) * vec3(0.0, -1.0, 0.0);
  vAt = vec2(position.x, position.z - ${ho.toFixed(4)});
  gl_Position = projectionMatrix * viewMatrix * world;
}`,vo=`
#include <common>
${W}
uniform sampler2D uPicture;
uniform float uHasPicture, uOpacity;
uniform mat3 uToStudio;
centroid varying vec3 vWorld, vTurn;
centroid varying vec2 vAt;
const vec2 HALF_SIZE = vec2(${(x.width/2).toFixed(4)}, ${(x.height/2).toFixed(4)});

// Distance to the display's outline; only the top corners are round, with a soft Apple-like curve.
float edge(vec2 p) {
  float r = p.y > 0.0 ? ${(x.corner*1.2).toFixed(3)} : 0.0;
  vec2 q = abs(p) - HALF_SIZE + r;
  vec2 m = max(q, 0.0);
  return min(max(q.x, q.y), 0.0) + pow(pow(m.x, 2.5) + pow(m.y, 2.5), 0.4) - r;
}

void main() {
  float d = edge(vAt), smooth_ = max(fwidth(d), 1e-4);
  float inside = clamp(0.5 - d / smooth_, 0.0, 1.0) * uHasPicture;
  vec3 picture = texture2D(uPicture, vAt / (HALF_SIZE * 2.0) + 0.5, -0.6).rgb;
  vec3 n = normalize(vTurn), toEye = normalize(cameraPosition - vWorld), ray = uToStudio * reflect(-toEye, n);
  float grazing = pow(1.0 - clamp(dot(n, toEye), 0.0, 1.0), 5.0);
  float box = smoothstep(0.1, 0.95, ray.y + ray.x * 0.22) * smoothstep(-0.5, 0.5, ray.z + 0.4);
  vec3 sheen = vec3(0.86, 0.93, 1.0) * (0.0005 + box * 0.0028) * (1.0 + grazing * 18.0);
  gl_FragColor = vec4(picture * inside + sheen, uOpacity);
  #include <colorspace_fragment>
  gl_FragColor.rgb += dither(gl_FragCoord.xy) * (1.0 - inside);
}`;function Rt(e){return new z({vertexShader:go,fragmentShader:vo,uniforms:{uOpacity:e.uOpacity,uPicture:{value:new De},uHasPicture:{value:0},uToStudio:e.uToStudio},transparent:!0,toneMapped:!1})}var xo=[{at:[0,9,-2.5],size:[15,7],color:[1,1.01,1.04],power:4.8,soft:.5},{at:[0,8,6.5],size:[18,8],color:[1,1,1.02],power:1.8,soft:1},{at:[0,-2.3,8.7],size:[22,11.5],color:[1,1,1.03],power:1.75,soft:1},{at:[-10,1,0],size:[11,11],color:[.94,.98,1.06],power:3.4,soft:.8},{at:[10,1,0],size:[10,11],color:[1.02,1,.98],power:2.8,soft:.8},{at:[0,4.6,-10],size:[18,2.2],color:[.76,.88,1.12],power:2.6,soft:.6}],_t={ceiling:[.06,.064,.074],floor:[.026,.028,.034]},yo=.012,wo=.1,Ao=60,So=({color:e,power:t,soft:r})=>new z({uniforms:{uColor:{value:new I(...e).multiplyScalar(t)},uSoft:{value:r}},vertexShader:"varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",fragmentShader:`uniform vec3 uColor; uniform float uSoft; varying vec2 vUv;
    void main() {
      vec2 edge = smoothstep(vec2(0.0), vec2(uSoft * 0.5), 0.5 - abs(vUv - 0.5));
      gl_FragColor = vec4(uColor * edge.x * edge.y, 1.0);
    }`,side:2,transparent:!0,blending:2,depthWrite:!1}),bo=()=>new z({uniforms:{uCeiling:{value:new I(..._t.ceiling)},uFloor:{value:new I(..._t.floor)}},vertexShader:"varying float vUp; void main() { vUp = normalize(position).y; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",fragmentShader:`uniform vec3 uCeiling, uFloor; varying float vUp;
    void main() { gl_FragColor = vec4(mix(uFloor, uCeiling, smoothstep(-0.15, 0.7, vUp)), 1.0); }`,side:Re,depthWrite:!1});function Ft(e){let t=new ke;t.add(new k(new He(30,32,16),bo())),xo.forEach(n=>{let a=new k(new te(...n.size),So(n));a.position.set(...n.at),a.lookAt(0,0,0),t.add(a)});let r=new Ye(e),o=r.fromScene(t,yo,wo,Ao);return r.dispose(),t.traverse(n=>{n.geometry?.dispose(),n.material?.dispose()}),o}var Lt={width:1500,depth:1300},Eo=(h.rear+h.front)/2,Mo=`
varying vec3 vWorld, vUp;
varying vec2 vAt;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  vUp = mat3(modelMatrix) * vec3(0.0, 1.0, 0.0);
  vAt = position.xz;
  gl_Position = projectionMatrix * viewMatrix * world;
}`,To=`
${ue}
${W}
uniform float uOpacity, uExposure;
uniform mat4 modelMatrix;
varying vec3 vWorld, vUp;
varying vec2 vAt;
const float PAGE_LEVEL = 9.0, UNDER = 0.9;
const vec2 HALF_BODY = vec2(${(S.width/2).toFixed(2)}, ${(S.depth/2).toFixed(2)});

float fromBody(vec2 p) {
  vec2 q = abs(p) - HALF_BODY + 14.0;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - 14.0;
}

// How freely a mirrored ray from the desk passes over the base on its way to the display.
float clearOfBody(vec2 p, vec3 ray) {
  vec2 way = ray.xz + vec2(1e-5), a = (-HALF_BODY - p) / way, b = (HALF_BODY - p) / way;
  vec2 low = min(a, b), high = max(a, b);
  float enter = max(max(low.x, low.y), 0.0), crossing = min(high.x, high.y) - enter;
  return mix(1.0, smoothstep(2.0, 26.0, ray.y * enter), smoothstep(-10.0, 70.0, crossing));
}

void main() {
  vec2 p = vAt;
  float d = fromBody(p), out_ = max(d, 0.0);
  float reach = 1.0 - smoothstep(0.0, 1.0, length(p / vec2(620.0, 520.0)));
  float contact = exp(-out_ / 2.6), hollow = exp(-out_ / 15.0), wide = exp(-out_ / 52.0);
  float shade = 1.0 - (1.0 - 0.75 * contact) * (1.0 - 0.6 * hollow) * (1.0 - 0.35 * wide);

  vec3 n = normalize(vUp), toEye = normalize(cameraPosition - vWorld), ray = reflect(-toEye, n);
  float fresnel = 0.035 + 0.5 * pow(1.0 - clamp(dot(n, toEye), 0.0, 1.0), 5.0);
  float clear = clearOfBody(p, normalize(ray * mat3(modelMatrix)));
  vec3 land = landing(vWorld, ray);
  vec3 screen = uGlow * (0.011 * bathed(vWorld, n) + fresnel * 0.34 * clear * seen(land, 0.42, vec2(1.0)));
  vec3 studio = vec3(0.0052, 0.0056, 0.0064) * exp(-out_ / 120.0);
  vec3 light = (screen + studio) * uExposure * (1.0 - shade) * reach;

  // The page is only nine steps above black, so both layers need dither to hide their rings. It
  // stays just under half a step: where there is no light or shade the page is left untouched.
  float alpha = shade * reach, speck = dither(gl_FragCoord.yx + 17.0) * 255.0 / PAGE_LEVEL * UNDER;
  alpha = clamp(alpha + speck, 0.0, 1.0) * uOpacity;
  gl_FragColor = vec4(light, 1.0);
  #include <colorspace_fragment>
  gl_FragColor.rgb = max(gl_FragColor.rgb + dither(gl_FragCoord.xy) * UNDER, 0.0) * uOpacity;
  gl_FragColor.a = alpha;
}`;function Bt(e){let t=new te(Lt.width,Lt.depth).rotateX(-Math.PI/2),r=new z({vertexShader:Mo,fragmentShader:To,uniforms:{...e},transparent:!0,toneMapped:!1,depthWrite:!1,blending:Fe,blendSrc:pe,blendDst:me,blendSrcAlpha:pe,blendDstAlpha:me}),o=new k(t,r);return o.position.z=Eo,o}var Io="laptop-legends.webp",zo=[.094,.106,.129],Gt={tint:[.034,.035,.037],matte:[.011,.0112,.0118]},Ro=.82,_o=.62,de={depth:-5,desk:-4,reflection:-3,body:0},Fo={MIRROR_FADE:1,MIRROR_HEIGHT:"7.4",MIRROR_STRENGTH:"0.5"},Lo=.5,Bo=8,Go=x.top-x.height/2,Oo=()=>({uGlow:{value:new I(0,0,0)},uScreenC:{value:new A},uScreenX:{value:new A},uScreenY:{value:new A},uScreenN:{value:new A},uScreenInv:{value:new Q},uToStudio:{value:new Ce},uPixel:{value:.001},uExposure:{value:Ro},uOpacity:{value:1}});function Po(e,t,r){let o={...e,uGrain:{value:Tt()}},n=l=>It(o,t,l),a={tint:zo,rough:.36,grain:.12},c={FACES_SCREEN:1};return{base:n({...a,defines:{...c,TRACKPAD:1}}),lid:n(a),dark:n({...Gt,rough:.5,gloss:.6}),keys:n({...Gt,rough:.5,grain:.1,gloss:.4,defines:{...c,KEYS:1},uniforms:{uLegends:{value:r},uBacklight:{value:_o}}}),logo:n({tint:[.2,.235,.29],rough:.13,polygonOffset:!0,polygonOffsetFactor:-1,polygonOffsetUnits:-2}),reflection:n({...a,rough:.44,defines:Fo,mirror:[1,-1,1],blending:_e,depthWrite:!1,premultipliedAlpha:!0}),glass:Rt(e)}}function C(e,t,r,o=de.body){let n=new k(t,r);return n.renderOrder=o,e.add(n),n}function Co(e,t){let r=zt(t);return e.map(o=>{let n=C(o.parent,o.geometry,r,de.depth);return n.visible=!1,n})}function Do(e,t,r){let o=new xe,n=new xe;n.position.y=ne,o.add(n);let a=[C(o,dt(),t.base),C(o,ht(),t.keys),C(n,At(),t.lid),C(n,St(),t.dark),C(n,bt(),t.glass)];r&&C(n,Et(),t.logo);let c=C(o,be(),t.reflection,de.reflection);c.scale.y=-1;let l=Bt(e);return l.renderOrder=de.desk,o.add(l),{object:o,lid:n,desk:l,copies:Co(a,e)}}var ze=new A,Ot=new A,Pt=new A,N=new A,j=new A,fe=new A,Ct=new ve,ko=new I;function Uo(e,t){t.matrixWorld.extractBasis(ze,Pt,Ot),e.uScreenC.value.set(0,$,Go).applyMatrix4(t.matrixWorld),e.uScreenX.value.copy(ze).multiplyScalar(x.width/2),e.uScreenY.value.copy(Ot).multiplyScalar(x.height/2),e.uScreenN.value.copy(Pt).normalize().negate(),e.uScreenInv.value.set(1/e.uScreenX.value.lengthSq(),1/e.uScreenY.value.lengthSq())}function No(e,t){N.setFromMatrixColumn(t.matrixWorld,1).normalize(),j.set(0,-1e-4,1).addScaledVector(N,-N.z).normalize(),fe.crossVectors(N,j),e.uToStudio.value.set(fe.x,fe.y,fe.z,N.x,N.y,N.z,j.x,j.y,j.z)}function Ho(e,t,r,o){r.getCurrentViewport(Ct),e.uPixel.value=2/(o.projectionMatrix.elements[5]*Ct.w*ze.setFromMatrixColumn(t.matrixWorld,0).length())}function Wo(e,t){return e.colorSpace===Pe&&!e.isRenderTargetTexture&&(e.colorSpace=ge),e.anisotropy=Math.max(e.anisotropy,t),e}async function Qr(e,{art:t="art/",logo:r=!0}={}){let o=Math.min(Bo,e.capabilities.getMaxAnisotropy()),n=await new We().loadAsync(`${t.replace(/\/?$/,"/")}${Io}`);n.anisotropy=o;let a=Oo(),c=Po(a,Ft(e),n),{object:l,lid:s,desk:d,copies:i}=Do(a,c,r),f=(p,u,v)=>{Uo(a,s),No(a,l),Ho(a,l,e,v)};for(let p of[d,i[0]])Object.assign(p,{onBeforeRender:f,frustumCulled:!1});let m={object:l,setLid(p){s.rotation.x=-p*Math.PI/180},setScreen(p){c.glass.uniforms.uPicture.value=Wo(p,o),c.glass.uniforms.uHasPicture.value=1},screenPoint(p,u,v=new A){return s.updateWorldMatrix(!0,!1),v.set((p-.5)*x.width,$,x.top-u*x.height).applyMatrix4(s.matrixWorld)},setGlow(p,u,v,w){let D=a.uGlow.value.setRGB(p,u,v,ge),Dt=.2126*D.r+.7152*D.g+.0722*D.b;D.lerp(ko.setScalar(Dt),1-Lo).multiplyScalar(w)},setOpacity(p){let u=Math.min(1,Math.max(0,p));a.uOpacity.value=u,l.visible=u>.002;for(let v of i)v.visible=u<.999}};return m.setLid(108),m}export{Qr as createLaptop};
