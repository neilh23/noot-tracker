// Shared builders for the NootTracker mockup screens. Each screen file calls app({...}).

function rng(seed){let a=seed>>>0;return()=>{a|=0;a=a+0x6D2B79F5|0;let t=Math.imul(a^a>>>15,1|a);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296}}

const C={red:'#d5544b',orange:'#dd832a',yellow:'#c2a01c',green:'#4aa25c',teal:'#2a9d99',blue:'#3d83d3',violet:'#8765d3',pink:'#cc5c9b',grey:'#7b858f',brown:'#9a7350'};

const ICONS={
play:'<path d="M4.5 2.8v10.4l8.5-5.2z" fill="currentColor" stroke="none"/>',
stop:'<rect x="3.5" y="3.5" width="9" height="9" rx="1.2" fill="currentColor" stroke="none"/>',
pause:'<rect x="3.5" y="3" width="3.2" height="10" rx="1" fill="currentColor" stroke="none"/><rect x="9.3" y="3" width="3.2" height="10" rx="1" fill="currentColor" stroke="none"/>',
rec:'<circle cx="8" cy="8" r="5" fill="currentColor" stroke="none"/>',
loop:'<path d="M3 7.5V7a3 3 0 0 1 3-3h6.5M10.5 1.8 12.8 4l-2.3 2.2M13 8.5V9a3 3 0 0 1-3 3H3.5M5.5 9.8 3.2 12l2.3 2.2"/>',
tostart:'<path d="M3.5 3v10"/><path d="M13 3v10L5.8 8z" fill="currentColor" stroke="none"/>',
metro:'<path d="M5.2 14h5.6L9.2 2H6.8zM8 10.5l4.2-6.2M5.9 10.5h4.2"/>',
search:'<circle cx="7" cy="7" r="4.2"/><path d="M10.2 10.2 14 14"/>',
folder:'<path d="M1.8 4.5a1 1 0 0 1 1-1h3l1.4 1.6h6a1 1 0 0 1 1 1v6.2a1 1 0 0 1-1 1H2.8a1 1 0 0 1-1-1z"/>',
help:'<path d="M6 6.2a2.1 2.1 0 1 1 3 1.9c-.7.4-1 .8-1 1.6M8 12.2v.3"/>',
lock:'<rect x="3.5" y="7" width="9" height="6.5" rx="1.3"/><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2"/>',
unlock:'<rect x="3.5" y="7" width="9" height="6.5" rx="1.3"/><path d="M5.5 7V5a2.5 2.5 0 0 1 4.8-1"/>',
phones:'<path d="M3 10V8a5 5 0 0 1 10 0v2"/><rect x="2" y="9.5" width="3" height="4.5" rx="1"/><rect x="11" y="9.5" width="3" height="4.5" rx="1"/>',
plus:'<path d="M8 3v10M3 8h10"/>',minus:'<path d="M3 8h10"/>',x:'<path d="M4 4l8 8M12 4l-8 8"/>',check:'<path d="M3.5 8.5l3 3 6-7"/>',
chevD:'<path d="M4 6l4 4 4-4"/>',chevR:'<path d="M6 4l4 4-4 4"/>',chevL:'<path d="M10 4L6 8l4 4"/>',chevU:'<path d="M4 10l4-4 4 4"/>',
link:'<path d="M6.5 9.5l3-3M7.2 4.6l.9-.9a2.5 2.5 0 0 1 3.5 3.5l-.9.9M8.8 11.4l-.9.9a2.5 2.5 0 0 1-3.5-3.5l.9-.9"/>',
power:'<path d="M8 2v6M4.6 4.4a5 5 0 1 0 6.8 0"/>',
tag:'<path d="M2.5 2.5h5l6 6-5 5-6-6z"/><circle cx="5.4" cy="5.4" r="1" fill="currentColor"/>',
sliders:'<path d="M2.5 4h11M2.5 8h11M2.5 12h11"/><circle cx="6" cy="4" r="1.7" fill="var(--m0)"/><circle cx="10.5" cy="8" r="1.7" fill="var(--m0)"/><circle cx="5" cy="12" r="1.7" fill="var(--m0)"/>',
star:'<path d="M8 1.8l1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.6l-3.8 2 .7-4.3-3.1-3 4.3-.6z" fill="currentColor"/>',
warn:'<path d="M8 2 14.5 13.5h-13z"/><path d="M8 6.5v3.3M8 11.6v.2"/>',
undo:'<path d="M5 3 2.5 5.5 5 8M2.5 5.5H9a4 4 0 0 1 0 8H6"/>',
wave:'<path d="M1.5 8h1.3l1-4 1.5 9 1.5-11 1.5 10 1.5-7 1 5 1-2h1.7"/>',
grid:'<rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1"/><rect x="9" y="2.5" width="4.5" height="4.5" rx="1"/><rect x="2.5" y="9" width="4.5" height="4.5" rx="1"/><rect x="9" y="9" width="4.5" height="4.5" rx="1"/>',
piano:'<rect x="2" y="3" width="12" height="10" rx="1.2"/><path d="M6 8.5V13M10 8.5V13"/><rect x="4.8" y="3" width="2.4" height="5.5" fill="currentColor" stroke="none"/><rect x="8.8" y="3" width="2.4" height="5.5" fill="currentColor" stroke="none"/>',
midi:'<circle cx="8" cy="8" r="6"/><circle cx="4.8" cy="8" r=".7" fill="currentColor"/><circle cx="11.2" cy="8" r=".7" fill="currentColor"/><circle cx="5.8" cy="5.6" r=".7" fill="currentColor"/><circle cx="10.2" cy="5.6" r=".7" fill="currentColor"/><circle cx="8" cy="4.6" r=".7" fill="currentColor"/>',
target:'<circle cx="8" cy="8" r="5.5"/><circle cx="8" cy="8" r="2" fill="currentColor"/>',
note:'<path d="M6 12V3.6l7-1.6v8.5"/><circle cx="4.3" cy="12" r="1.8" fill="currentColor"/><circle cx="11.3" cy="10.5" r="1.8" fill="currentColor"/>',
sine:'<path d="M1.5 8c1.4-6.5 3.6-6.5 5 0s3.6 6.5 5 0c.6-2.6 1.6-4 3-4"/>',
out:'<path d="M2.5 6h2.5l3.5-3v10L5 10H2.5z"/><path d="M11 5.5a3.5 3.5 0 0 1 0 5M12.8 3.6a6 6 0 0 1 0 8.8"/>',
mic:'<rect x="6" y="1.8" width="4" height="7.5" rx="2"/><path d="M3.8 7.5a4.2 4.2 0 0 0 8.4 0M8 11.7V14"/>',
fx:'<path d="M2 12c3 0 3-8 6-8s3 8 6 8"/>',
box:'<rect x="2.5" y="2.5" width="11" height="11" rx="2"/><path d="M2.5 6.5h11"/>',
grip:'<circle cx="6" cy="4" r=".9" fill="currentColor"/><circle cx="10" cy="4" r=".9" fill="currentColor"/><circle cx="6" cy="8" r=".9" fill="currentColor"/><circle cx="10" cy="8" r=".9" fill="currentColor"/><circle cx="6" cy="12" r=".9" fill="currentColor"/><circle cx="10" cy="12" r=".9" fill="currentColor"/>',
magnet:'<path d="M4 2.5v6a4 4 0 0 0 8 0v-6h-2.6v6a1.4 1.4 0 0 1-2.8 0v-6zM4 5h2.6M9.4 5H12"/>',
eye:'<path d="M1.5 8s2.4-4.5 6.5-4.5S14.5 8 14.5 8 12.100 12.5 8 12.5 1.5 8 1.5 8z"/><circle cx="8" cy="8" r="1.8"/>',
scissors:'<circle cx="4" cy="4.5" r="1.8"/><circle cx="4" cy="11.500" r="1.8"/><path d="M5.5 5.5 14 12M5.5 10.5 14 4"/>',
expand:'<path d="M9.5 2.500H13.500V6.500M6.500 13.500H2.500V9.500M13.500 2.500 9 7M2.500 13.500 7 9"/>',
save:'<path d="M3 2.500h8l2.500 2.500V13.500H3zM5.500 2.500v3.500h4.500V2.500M5.500 13.500V9.500h5v4"/>',
clock:'<circle cx="8" cy="8" r="6"/><path d="M8 4.500V8l2.500 1.500"/>',
cpu:'<rect x="4" y="4" width="8" height="8" rx="1.2"/><path d="M6.500 1.800V4M9.500 1.800V4M6.500 12v2.200M9.500 12v2.200M1.800 6.500H4M1.800 9.500H4M12 6.500h2.200M12 9.500h2.200"/>',
keys:'<rect x="1.500" y="4" width="13" height="8" rx="1.500"/><path d="M4 6.500h.2M6.600 6.500h.2M9.200 6.500h.2M11.800 6.500h.2M4.500 9.500h7"/>',
pedal:'<path d="M3 12.500 5 4.500h6l2 8zM6 7h4M5.500 9.500h5"/>',
split:'<path d="M2 8h4l3-4h5M6 8l3 4h5"/>',
snow:'<path d="M8 2v12M2.800 5l10.400 6M13.200 5 2.800 11"/>',
dice:'<rect x="2.500" y="2.500" width="11" height="11" rx="2"/><circle cx="5.500" cy="5.500" r=".9" fill="currentColor"/><circle cx="10.500" cy="10.500" r=".9" fill="currentColor"/><circle cx="8" cy="8" r=".9" fill="currentColor"/>',
next:'<path d="M3 8h9M8.500 4.500 12 8l-3.500 3.500"/>',
trash:'<path d="M3 4.500h10M6 4.500V3h4v1.500M4.500 4.500l.6 8.500h5.800l.6-8.500"/>',
file:'<path d="M4 2h5.500L12.500 5v9H4zM9.500 2v3h3"/>',
palette:'<circle cx="8" cy="8" r="6"/><circle cx="5.500" cy="6.500" r=".9" fill="currentColor"/><circle cx="8.500" cy="5" r=".9" fill="currentColor"/><circle cx="10.800" cy="7.500" r=".9" fill="currentColor"/>',
group:'<rect x="2" y="2" width="12" height="12" rx="2.500" stroke-dasharray="2.500 2"/><rect x="5" y="5" width="6" height="6" rx="1" />'
};
function icon(n,s){s=s||14;return `<svg class="ic" width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[n]||''}</svg>`}
const kbd=(k)=>`<span class="kbd">${k}</span>`;
const chip=(t,c,cls)=>`<span class="chip ${c?'c':''} ${cls||''}" ${c?`style="--c:${c}"`:''}>${t}</span>`;
const cb=(on)=>`<span class="cb ${on?'on':''}">${on?icon('check',10):''}</span>`;
const sw=(on)=>`<span class="sw ${on?'on':''}"></span>`;
const field=(t,o)=>{o=o||{};return `<span class="field ${o.focus?'focus':''} ${o.mono?'mono':''}" style="${o.w?`width:${o.w}px;`:''}${o.style||''}">${o.icon?icon(o.icon,12):''}<span class="grow">${t}</span>${o.unit?`<i>${o.unit}</i>`:''}${o.dd?icon('chevD',11):''}</span>`};
const seg=(items,on)=>`<span class="seg">${items.map((t,i)=>`<span class="${i===on||t===on?'on':''}">${t}</span>`).join('')}</span>`;
const vu=(v,h,w)=>`<span class="vu" style="height:${h||40}px;${w?`width:${w}px;`:''}"><i style="--v:${v}"></i></span>`;
const vu2=(l,r,h,w)=>`<span class="vu2">${vu(l,h,w)}${vu(r,h,w)}</span>`;
const hbar=(v,cls,style)=>`<span class="hbar ${cls||''}" style="display:block;${style||''}"><i style="--v:${v}"></i></span>`;
const cursor=(x,y,kind)=>`<svg class="cursor" style="left:${x}px;top:${y}px" viewBox="0 0 18 22"><path d="${kind==='hand'?'M5 10V3.500a1.500 1.500 0 0 1 3 0V9l5.500 1.200a1.800 1.800 0 0 1 1.400 2l-.7 5.300a2 2 0 0 1-2 1.700H8.200a2 2 0 0 1-1.600-.8L2.600 13a1.400 1.400 0 0 1 2.200-1.700z':'M2 1.500v16l4.300-4 2.700 6.300 2.600-1.100-2.700-6.200H15z'}" fill="#fff" stroke="#111" stroke-width="1.300" stroke-linejoin="round"/></svg>`;
const tooltip=(x,y,t,k)=>`<div class="tt" style="left:${x}px;top:${y}px">${t}${k?kbd(k):''}</div>`;

const DEFS=`<svg width="0" height="0" style="position:absolute"><defs>
<linearGradient id="kcap" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--cap1)"/><stop offset="1" stop-color="var(--cap2)"/></linearGradient>
</defs></svg>`;

// knob({v:0..1,size,label,text,color,mod:[lo,hi,now],tag,ghost})
function knob(o){
  const s=o.size||36,c=s/2,R=c-(o.mod?5.500:3.500),sw=Math.max(2.500,s/13);
  const pt=(v,r)=>{const a=(135+270*v)*Math.PI/180;return [(c+r*Math.cos(a)).toFixed(2),(c+r*Math.sin(a)).toFixed(2)]};
  const arc=(a,b,r)=>{const p=pt(a,r),q=pt(b,r);return `M${p[0]} ${p[1]}A${r} ${r} 0 ${(b-a)*270>180?1:0} 1 ${q[0]} ${q[1]}`};
  const col=o.color||'var(--accent)',v=o.v;
  const from=o.bi?0.500:0,a=Math.min(from,v),b=Math.max(from,v);
  const p1=pt(v,R-sw-1.500),p2=pt(v,R-sw-Math.max(5,s*0.220));
  let g=`<path d="${arc(0,1,R)}" stroke="var(--m4)" stroke-width="${sw}" fill="none" stroke-linecap="round"/>`;
  if(b-a>0.005)g+=`<path d="${arc(a,b,R)}" stroke="${col}" stroke-width="${sw}" fill="none" stroke-linecap="round"/>`;
  g+=`<circle cx="${c}" cy="${c+0.800}" r="${R-sw-0.200}" fill="rgba(20,28,38,.25)"/><circle cx="${c}" cy="${c}" r="${R-sw-0.500}" fill="url(#kcap)" stroke="var(--m5)" stroke-width="1"/>`;
  g+=`<path d="M${p2[0]} ${p2[1]}L${p1[0]} ${p1[1]}" stroke="var(--ink)" stroke-width="${Math.max(1.800,s/18)}" stroke-linecap="round"/>`;
  if(o.mod){const m=o.mod,d=pt(m[2],c-1.500);g+=`<path d="${arc(m[0],m[1],c-1.500)}" stroke="var(--ctl)" stroke-width="2" fill="none" stroke-linecap="round" opacity=".55"/><circle cx="${d[0]}" cy="${d[1]}" r="2.600" fill="var(--ctl)" stroke="var(--m0)" stroke-width="1"/>`}
  if(o.ghost!=null){const d=pt(o.ghost,R);g+=`<circle cx="${d[0]}" cy="${d[1]}" r="3" fill="var(--m0)" stroke="var(--ink3)" stroke-width="1.500" stroke-dasharray="2 1.500"/>`}
  return `<span class="knob">${o.tag?`<span class="ktag">${icon('tag',9)}</span>`:''}<svg width="${s}" height="${s}" viewBox="0 0 ${s} ${s}">${g}</svg>${o.label?`<span class="kl">${o.label}</span>`:''}${o.text?`<span class="kv2">${o.text}</span>`:''}</span>`;
}
const fader=(v,h,c)=>`<span class="fader" style="height:${h}px;--v:${v};${c?`--c:${c}`:''}"><span class="slot"></span><span class="fill"></span><span class="fc"></span></span>`;
const hfader=(v,w,c)=>`<span class="hfader" style="display:block;width:${w}px;--v:${v};${c?`--c:${c}`:''}"><span class="slot"></span><span class="fill"></span><span class="fc"></span></span>`;

// waveform path: kind 'drum' | 'tone' | 'vox' | 'gtr'
function wavePath(seed,w,h,kind,hits){
  const r=rng(seed),n=Math.floor(w/2),mid=h/2;let up=[],dn=[];
  let env=0,sm=0;
  for(let i=0;i<n;i++){
    const t=i/n;
    if(kind==='drum'){const k=hits||8,ph=(t*k)%1;const big=(Math.floor(t*k)%2===0)?1:.62;env=Math.exp(-ph*5.500)*big*(.75+.25*r())+.04}
    else if(kind==='gtr'){const k=hits||4,ph=(t*k)%1;env=(.35+.65*Math.exp(-ph*2.200))*(.7+.3*Math.sin(t*37+seed))}
    else if(kind==='vox'){sm+=(r()-.5)*.3;sm=Math.max(-.5,Math.min(.5,sm));const gate=Math.sin(t*Math.PI*(hits||5)+seed)>-.35?1:.06;env=(.45+sm)*gate}
    else{sm+=(r()-.5)*.18;sm=Math.max(-.3,Math.min(.3,sm));env=.6+sm}
    const a=Math.max(.02,Math.min(1,env))*(.75+.25*r())*mid*.95;
    up.push(`${(i*2).toFixed(0)} ${(mid-a).toFixed(1)}`);dn.push(`${(i*2).toFixed(0)} ${(mid+a*(.85+.15*r())).toFixed(1)}`);
  }
  return `M${up.join('L')}L${dn.reverse().join('L')}Z`;
}
const wave=(seed,w,h,kind,col,hits)=>`<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" style="display:block"><path d="${wavePath(seed,w,h,kind,hits)}" fill="${col||'var(--ink2)'}"/></svg>`;

// ---------- app shell ----------
function app(o){
  const t=Object.assign({pos:'1.1.1',time:'0:00.0',bpm:'124.00',sig:'4/4',key:'A min',chord:'Am',mode:'Song',cpu:12,head:.18,mL:0,mR:0,metro:false},o.t||{});
  const WS=[['song','Song','F1','grid'],['modules','Modules','F2','box'],['pattern','Pattern','F3','note'],['controllers','Controllers','F4','sliders'],['settings','Settings','F5','cpu']];
  document.title=o.title||'noot';
  document.body.className=(o.dark?'dark ':'')+(o.cls||'');
  const top=`<div class="top metal">
    <div class="logo"><span class="mark">${icon('wave',15)}</span>noot</div>
    <div class="menus"><span>File</span><span>Edit</span><span>View</span><span>Help</span></div>
    <div class="proj">${icon('folder',13)}<b>${o.project||'Untitled'}</b>${o.dirty===false?'':'<span class="dot" title="unsaved"></span>'}${o.projNote?`<span class="dim">${o.projNote}</span>`:''}</div>
    <div class="tabs">${WS.map(w=>`<span class="tab ${o.ws===w[0]?'on':''}">${icon(w[3],13)}${w[1]}${kbd(w[2])}</span>`).join('')}</div>
    <div class="right">
      <span class="search ${o.searching?'focus':''}">${icon('search',13)}Search commands${kbd('Ctrl+K')}</span>
      <span class="btn sm ${o.browser?'on':''}">${icon('folder',12)}Browser ${kbd('F9')}</span>
      <span class="btn sm ${o.help===false?'':'on'}">${icon('help',12)}Help ${kbd('F10')}</span>
      <span class="btn sm ${o.full?'on':''}">${icon('expand',12)}Full screen ${kbd('F11')}</span>
    </div></div>`;
  const tr=`<div class="transport metal">
    <div class="tgrp"><span class="tb">${icon('tostart',15)}</span><span class="tb play ${t.playing?'on':''}">${icon('play',15)}</span><span class="tb">${icon('stop',15)}</span><span class="tb">${icon('pause',15)}</span><span class="tb rec ${t.rec?'on':''}">${icon('rec',15)}</span><span class="tb tog ${t.loop?'on':''}">${icon('loop',15)}</span></div>
    <div class="lcd">
      <div class="f"><small>Bar . beat . row</small><b>${t.pos}</b></div>
      <div class="f s"><small>Time</small><b>${t.time}</b></div>
      <div class="f"><small>Tempo</small><b>${t.bpm}</b></div>
      <div class="f s"><small>Sig</small><b>${t.sig}</b></div>
      <div class="f s"><small>Key</small><b>${t.key}</b></div>
      <div class="f s"><small>Chord now</small><b>${t.chord}</b></div>
    </div>
    <div class="tgrp"><span class="btn">Tap</span><span class="btn sq">${icon('minus',12)}</span><span class="btn sq">${icon('plus',12)}</span></div>
    <span class="btn ${t.metro?'on':''}">${icon('metro',14)}Click</span>
    ${seg(['Song','Pattern'],t.mode)}
    <span class="chip ${t.link?'blue':''}">${icon('link',11)}${t.link||'Sync off'}</span>
    <div class="right" style="gap:10px">
      <span class="btn ${t.capture?'blue':''}">${icon('target',13)}Capture ${t.capture?'':kbd('Ctrl+Shift+C')}</span>
      <span class="btn ${t.cue?'on':''}">${icon('phones',13)}Cue</span>
      <span class="btn ${t.lock?'acc':''}">${icon(t.lock?'lock':'unlock',13)}${t.lock?'Locked':'Lock'}</span>
      <span class="btn red" style="font-weight:600;letter-spacing:.03em">PANIC</span>
      <span class="sep"></span>
      <div class="stat"><span class="cap"><span>CPU</span><span class="mono">${t.cpu}%</span></span>${hbar(t.cpu/100)}</div>
      <div class="stat"><span class="cap"><span>Dropout risk</span></span>${hbar(t.head)}</div>
      <div class="stat" style="min-width:120px"><span class="cap"><span>Main out</span><span class="mono">${t.db||'-inf'} dB</span></span><div class="col" style="gap:2px">${hbar(t.mL)}${hbar(t.mR)}</div></div>
    </div></div>`;
  let help='<div></div>';
  if(o.help){const h=o.help;help=`<div class="help ${h.big?'big':''}"><span class="hq">${icon('help',14)}</span><span class="ctx">${h.ctx}</span>
    ${h.html||`<span class="keys">${(h.keys||[]).map(k=>`<span class="k">${kbd(k[0])}${k[1]}</span>`).join('')}</span>`}
    ${h.tip?`<span class="tip">${h.tip}</span>`:'<span class="grow"></span>'}<span class="btn sm sq ghost">${icon(h.big?'chevD':'chevU',12)}</span><span class="btn sm sq ghost">${icon('x',12)}</span></div>`}
  const s=Object.assign({msg:'Ready',kind:'',audio:'ALSA - Scarlett 4i4 - 48 kHz - 256 samples - 5.3 ms',drop:0,midi:'Keystation 49',saved:'Autosaved 2 min ago'},o.status||{});
  const status=`<div class="status metal"><span class="msg ${s.kind}">${s.kind==='warn'?icon('warn',13):s.kind==='rec'?'<span class="led rec"></span>':s.kind==='ok'?icon('check',13):''}${s.msg}</span>
    <span class="r">${s.undo?`<span class="it">${icon('undo',12)}Undo: ${s.undo}</span>`:''}<span class="it">${icon('save',12)}${s.saved}</span><span class="it"><span class="led ${s.midiOn?'on':''}"></span>MIDI in: ${s.midi}</span><span class="it">${icon('out',12)}${s.audio}</span><span class="it">Dropouts: <b>${s.drop}</b></span></span></div>`;
  if(o.full){document.body.innerHTML=DEFS+`<div class="app full"><div class="main"><div class="work">${o.body||''}</div></div>${o.overlay||''}</div>`;return}
  document.body.innerHTML=DEFS+`<div class="app">${top}${tr}<div class="main">${o.browser?browser(o.browser):''}<div class="work">${o.body||''}</div></div>${help}${status}${o.overlay||''}</div>`;
}

// ---------- browser side panel ----------
function browser(b){
  const cats=['All','Samples','Presets','Groups','Plugins','Modules','Chords','Projects'];
  return `<div class="side" style="width:${b.w||290}px">
    <div class="shead"><h4>Browser</h4><span class="grow"></span><span class="btn sm sq ghost">${icon('star',12)}</span><span class="btn sm sq ghost">${icon('x',12)}</span></div>
    <div class="sbody">
      ${field(b.q||'<span class="dim">Search everything</span>',{icon:'search',focus:!!b.q,style:'width:100%;height:28px'})}
      <div class="btabs">${cats.map(c=>`<span class="chip ${c===(b.cat||'All')?'on':''}">${c}</span>`).join('')}</div>
      ${b.tags?`<div class="row" style="gap:4px;flex-wrap:wrap"><span class="cap">Tags</span>${b.tags.map(t=>chip(t[0],t[1])).join('')}</div>`:''}
      <div class="well grow" style="padding:4px;overflow:hidden">
        ${b.items.map(it=>it.head?`<div class="cap" style="padding:7px 6px 3px">${it.head}</div>`:`<div class="bitem ${it.on?'on':''}">${it.pv===false?`<span style="color:${it.c||'var(--ink3)'}">${icon(it.icon||'box',14)}</span>`:`<span class="pv">${icon(it.on?'stop':'play',9)}</span>`}<span class="nm">${it.n}</span><span class="meta">${it.fav?`<span class="star">${icon('star',10)}</span>`:''}${it.m||''}</span></div>`).join('')}
      </div>
      ${b.preview?`<div class="panel" style="padding:8px"><div class="row"><b class="grow" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${b.preview.n}</b><span class="dim mono">${b.preview.len}</span></div>
        <div class="well" style="margin:6px 0;padding:2px 0;border-radius:5px;position:relative">${wave(b.preview.seed||5,(b.w||290)-38,38,b.preview.kind||'drum','var(--sel)',b.preview.hits)}<span style="position:absolute;left:38%;top:0;bottom:0;border-left:1.5px solid var(--accent)"></span></div>
        <div class="row" style="gap:6px;white-space:nowrap">${sw(true)}<span>In time with song</span><span class="grow"></span><span class="dim">${b.preview.info||''}</span></div></div>`:''}
    </div></div>`;
}

// ---------- module graph ----------
const TICON={source:'wave',effect:'fx',sink:'out',mod:'sine',group:'group',note:'note'};
function modBox(m){
  const body=m.body!=null?m.body:(m.knobs||[]).map(k=>knob(Object.assign({size:28,color:m.c},k))).join('');
  const inY=m.inY||46,outY=m.outY||46;
  let ports='';
  if(m.in===true||(m.in!==false&&m.type!=='mod'&&m.type!=='source'))ports+=`<span class="port in ${m.inKind||''}" style="left:0;top:${inY}px"></span>`;
  if(m.out!==false&&m.type!=='sink')ports+=`<span class="port out ${m.type==='mod'?'ctl':(m.outKind||'')}" style="left:100%;top:${outY}px"></span>`;
  (m.ports||[]).forEach(p=>{ports+=`<span class="port ${p.side} ${p.kind||''}" style="left:${p.side==='in'?0:'100%'};top:${p.y}px">${p.label?`<small>${p.label}</small>`:''}</span>`});
  return `<div class="mod ${m.sel?'sel':''} ${m.cls||''}" style="left:${m.x}px;top:${m.y}px;width:${m.w||164}px;height:${m.h||104}px;--c:${m.c||C.grey}">
    <div class="mh">${icon(m.icon||TICON[m.type]||'box',13)}<b>${m.name}</b>${m.badge||''}<span class="msb"><i class="m ${m.mute?'on':''}">M</i><i class="s ${m.solo?'on':''}">S</i><i class="b ${m.byp?'on':''}">B</i></span></div>
    <div class="mb">${body}</div>
    <div class="mf"><span>${m.sub||''}</span>${hbar(m.lvl==null?.5:m.lvl,'','flex:1;height:4px')}<span class="mono">${m.cpu||'0.4'}%</span></div>${ports}</div>`;
}
function graph(o){
  const M={};o.mods.forEach(m=>M[m.id]=m);
  const col={audio:'var(--audio)',note:'var(--note)',ctl:'var(--ctl)'};
  let s='';
  (o.links||[]).forEach(l=>{
    const a=M[l.a],b=M[l.b];
    let x1=a.x+(a.w||164),y1=a.y+(l.ay||a.outY||46),x2=b.x,y2=b.y+(l.by||b.inY||46);
    if(l.bx!=null){x2=b.x+l.bx;y2=b.y+(l.by||0)}
    const dx=Math.max(36,Math.abs(x2-x1)*.45);
    const d=l.bx!=null?`M${x1} ${y1}C${x1+dx} ${y1},${x2} ${y2+(l.bdy||60)},${x2} ${y2}`:`M${x1} ${y1}C${x1+dx} ${y1},${x2-dx} ${y2},${x2} ${y2}`;
    const k=l.kind||'audio',w=l.w||(k==='audio'?2.600:k==='note'?2.200:1.800);
    const mk=(l.gate?'G':'')+(l.lim?'L':'')+(l.comp?'C':'');
    if(l.shut)s+='<g opacity=".38">';
    if(l.sel)s+=`<path d="${d}" stroke="var(--sel)" stroke-width="${w+5}" fill="none" opacity=".35" stroke-linecap="round"/>`;
    s+=`<path d="${d}" stroke="${col[k]}" stroke-width="${w}" fill="none" ${l.mute?'stroke-dasharray="3 5" opacity=".5"':k==='ctl'?'stroke-dasharray="5 3"':''} stroke-linecap="round"/>`;
    if(l.bx==null&&l.handle!==false){const mx=(x1+x2)/2,my=(y1+y2)/2;
      s+=`<circle cx="${mx}" cy="${my}" r="${l.sel?6.500:5}" fill="var(--m0)" stroke="${l.sel?'var(--sel)':col[k]}" stroke-width="2"/>`;
      if(l.label)s+=`<g transform="translate(${mx},${my-9})"><rect x="${-l.label.length*3.100-5}" y="-13" width="${l.label.length*6.200+10}" height="15" rx="7.500" fill="var(--m0)" stroke="var(--m4)"/><text x="0" y="-2" text-anchor="middle" font-size="10" font-family="Inconsolata,monospace" fill="var(--ink2)">${l.label}</text></g>`;
      if(mk.length===1)s+=`<text x="${mx}" y="${my+3.2}" text-anchor="middle" font-size="7.5" font-weight="600" font-family="Montserrat" fill="${col[k]}">${mk}</text>`;
      if(mk.length>1){const pw=mk.length*9+6;s+=`<rect x="${mx-pw/2}" y="${my-6.5}" width="${pw}" height="13" rx="6.5" fill="var(--m0)" stroke="${l.sel?'var(--sel)':col[k]}" stroke-width="2"/>`+mk.split('').map((c,i)=>`<text x="${mx-(mk.length-1)*4.5+i*9}" y="${my+3.2}" text-anchor="middle" font-size="7.5" font-weight="600" font-family="Montserrat" fill="${col[k]}">${c}</text>`).join('')}}
    if(l.shut)s+='</g>';
  });
  return `<div class="graph" style="${o.style||''}">${(o.groups||[]).map(g=>`<div class="grp" style="left:${g.x}px;top:${g.y}px;width:${g.w}px;height:${g.h}px;--c:${g.c}"><span class="gh">${icon('group',12)}${g.name}${g.note?`<span style="font-weight:300;opacity:.85">${g.note}</span>`:''}</span></div>`).join('')}
    <svg class="wires">${s}</svg>${o.mods.map(modBox).join('')}${o.extra||''}</div>`;
}
function minimap(mods,vp,scale){scale=scale||.085;return `<div class="minimap">${mods.map(m=>`<i style="left:${m.x*scale+8}px;top:${m.y*scale+8}px;width:${(m.w||164)*scale}px;height:${(m.h||104)*scale}px;--c:${m.c||C.grey}"></i>`).join('')}<span class="vp" style="left:${vp[0]}px;top:${vp[1]}px;width:${vp[2]}px;height:${vp[3]}px"></span></div>`}
const linkLegend=(st)=>`<div class="legend" style="${st||''}"><span><i style="background:var(--audio)"></i>Audio</span><span><i style="background:var(--note)"></i>Notes / MIDI</span><span><i style="background:var(--ctl)"></i>Control</span><span class="lmks"><b>G</b><b>L</b><b>C</b>gate, limiter, compressor on a link</span></div>`;

// ---------- tracker ----------
// cols: [{k:'note',w:3},{k:'inst',w:2},...]; data: {row:[...values]}; o:{rows,rpb,beats,rh,cur:[row,col],play,sel:[r0,r1,c0,c1],from,to}
const EMPTY={note:'---',inst:'..',vol:'..',pan:'..',dly:'..',fx:'....',par:'..',chn:'..',cnd:'...',fin:'...'};
function trackCols(cols,data,o){
  let h='';const from=o.from||0,to=o.to==null?o.rows:o.to,bpb=o.beats||4;
  for(let r=from;r<to;r++){
    const d=data[r]||[];
    const cls=(r%(o.rpb*bpb)===0?'bar':r%o.rpb===0?'beat':'')+(o.play===r?' play':'')+(o.cur&&o.cur[0]===r?' cur':'');
    h+=`<div class="trow ${cls}">${o.nums===false?'':`<span class="rn">${String(r).padStart(2,'0')}</span>`}`;
    cols.forEach((c,i)=>{
      if(c.k==='gap'){h+='<span class="tc gap"></span>';return}
      const v=d[i];const isCur=o.cur&&o.cur[0]===r&&o.cur[1]===i;
      const inSel=o.sel&&r>=o.sel[0]&&r<=o.sel[1]&&i>=o.sel[2]&&i<=o.sel[3];
      h+=`<span class="tc ${c.k} ${v?'':'e'} ${v==='OFF'||v==='CUT'?'off':''} ${isCur?'csr':''} ${inSel?'selc':''}">${v||EMPTY[c.k]}</span>`});
    h+='</div>';
  }
  return h;
}
function trackHead(cols,nums){return `<div class="thead">${nums===false?'':'<span class="rn" style="width:34px;display:inline-block"></span>'}${cols.map(c=>c.k==='gap'?'<span class="tc gap" style="height:24px"></span>':`<span class="tc" style="width:${(EMPTY[c.k].length)*7.530+8}px;overflow:hidden">${c.l||''}</span>`).join('')}</div>`}

// tiny piano keyboard: miniKeys({oct,w,h,strong:[pc..],light:[pc..],from:pcIndexOfFirstOctave})
function miniKeys(o){
  const oct=o.oct||2,w=o.w,h=o.h,ww=w/(7*oct),bw=ww*.62,bh=h*.6,W=[0,2,4,5,7,9,11],B=[[1,0],[3,1],[6,3],[8,4],[10,5]];
  const st=o.strong||[],li=o.light||[],sc=o.sc||'var(--accent)';let s='';
  for(let k=0;k<oct;k++)W.forEach((pc,i)=>{const x=(k*7+i)*ww;const f=st.includes(pc)?sc:li.includes(pc)?`color-mix(in srgb,${sc} 22%,#fff)`:'#fbfbfc';s+=`<rect x="${x.toFixed(1)}" y="0" width="${ww.toFixed(1)}" height="${h}" rx="1.500" fill="${f}" stroke="#8c949d" stroke-width=".8"/>`});
  for(let k=0;k<oct;k++)B.forEach(b=>{const x=(k*7+b[1]+1)*ww-bw/2;const f=st.includes(b[0])?sc:li.includes(b[0])?`color-mix(in srgb,${sc} 45%,#30363c)`:'#2b3036';s+=`<rect x="${x.toFixed(1)}" y="0" width="${bw.toFixed(1)}" height="${bh.toFixed(1)}" rx="1.200" fill="${f}" stroke="#1e2329" stroke-width=".6"/>`});
  return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" style="display:block">${s}</svg>`;
}
