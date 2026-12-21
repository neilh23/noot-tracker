// Controller editor family builders (desk controllers, looper strips, routing matrix). Loaded after ui.js.

const midiBadge=(t,cls)=>t?`<span class="mbadge ${cls||''}">${icon('midi',9)}${t}</span>`:'';
const HDL=['tl','tr','bl','br','tm','bm','ml','mr'].map(h=>`<span class="hdl ${h}"></span>`).join('');

// generic controller frame on the desk: o:{x,y,w,h,label,midi,sel,c}
function ctl(o,inner){
  const top=o.w>=200;
  return `<div class="ctl ${o.sel?'sel':''} ${o.cls||''}" style="left:${o.x}px;top:${o.y}px;width:${o.w}px;height:${o.h}px;--c:${o.c||'var(--accent)'}">${o.label?`<div class="cl"><span class="cn">${o.label}</span>${o.hx||''}${top?midiBadge(o.midi):''}</div>`:''}<div class="cb2" style="${o.bstyle||''}">${inner}</div>${!top&&o.midi?`<div class="cfoot">${midiBadge(o.midi)}</div>`:''}${o.sel?HDL:''}</div>`;
}
const divider=(x,y,w,t)=>`<div class="divl" style="left:${x}px;top:${y}px;width:${w}px">${t}</div>`;
const cfad=(v,h,c,touch)=>`<span class="cfad" style="height:${h}px;--v:${v};--c:${c||'var(--accent)'}"><span class="ticks"></span><span class="slot"></span><span class="fill"></span><span class="cap ${touch?'touch':''}"></span></span>`;
const mscale=(h)=>`<span class="mscale" style="height:${h}px"><span>0</span><span>-6</span><span>-12</span><span>-24</span><span>-48</span></span>`;
function cSlider(o){const H=o.h-108;return ctl(o,`<div class="row" style="gap:9px;align-items:flex-end">${vu2(o.l,o.r,H,6)}${cfad(o.v,H,o.c,o.touch)}</div><span class="cval">${o.text}</span>`)}
function cMeter(o){const H=o.h-(o.midi?108:90);return ctl(o,`<div class="row" style="gap:6px;align-items:stretch">${mscale(H)}${vu2(o.l,o.r,H,14)}</div><span class="cval">${o.text}</span>`)}
function cKnob(o){return ctl(o,`${knob({size:o.size||70,v:o.v,color:o.c,mod:o.mod,ghost:o.ghost,bi:o.bi})}<span class="cval">${o.text}</span>${o.sub?`<span class="csub">${o.sub}</span>`:''}`)}
const xfade=(v,a,b)=>`<div class="xf" style="--v:${v};--ca:${a};--cb:${b}"><span class="slot"></span><span class="mid"></span><span class="cap"></span></div>`;
// X/Y viewport: o:{w,h,px,py,c,corners:{tl:[name,sub],...},touch,ds,trail}
function xy(o){
  const cs=o.corners||{};
  return `<div class="xy" style="width:${o.w}px;height:${o.h}px;--px:${o.px};--py:${o.py};--c:${o.c};${o.ds?`--ds:${o.ds}px`:''}">${o.trail?`<svg class="trail" viewBox="0 0 100 100" preserveAspectRatio="none"><path d="${o.trail}" fill="none" stroke="${o.c}" stroke-width="2" opacity=".4" vector-effect="non-scaling-stroke" stroke-linecap="round" stroke-linejoin="round"/></svg>`:''}<span class="xh"></span><span class="xv"></span>${Object.keys(cs).map(k=>`<span class="xc ${k}">${cs[k][0]}${cs[k][1]?`<small>${cs[k][1]}</small>`:''}</span>`).join('')}<span class="xdot ${o.touch?'touch':''}"></span></div>`;
}
// toggle switch: a lever thrown towards one of n positions, with a lamp beside each. Position is shown by the lever, the lit lamp and the named box, not by colour alone.
function lever(p,n,h,c){c=c||'var(--accent)';const cy=h/2,py=i=>h*(i+.5)/n,d=py(p)-cy,len=Math.sign(d)*Math.min(62,Math.abs(d)*.72),ty=cy+len;let s='';
  s+=`<rect x="5" y="4" width="50" height="${h-8}" rx="11" style="fill:var(--m2);stroke:var(--m5)"/><rect x="6" y="5" width="48" height="${h-10}" rx="10" fill="none" style="stroke:var(--hi)"/>`;
  [18,h-18].forEach(y=>{s+=`<circle cx="24" cy="${y}" r="3.5" style="fill:var(--m4);stroke:var(--m5)"/><path d="M21.5 ${y}h5" style="stroke:var(--ink4)" stroke-width="1"/>`});
  for(let i=0;i<n;i++){const on=i===p;s+=`<path d="M38 ${py(i)}h4" style="stroke:var(--ink4)" stroke-width="1.5" stroke-linecap="round"/>`+(on?`<circle cx="48" cy="${py(i)}" r="8" fill="${c}" opacity=".22"/>`:'')+`<circle cx="48" cy="${py(i)}" r="4.5" ${on?`fill="${c}" stroke="#fff"`:'style="fill:var(--m4);stroke:var(--m5)"'} stroke-width="1"/>`}
  s+=`<circle cx="24" cy="${cy}" r="16" style="fill:var(--cap2);stroke:var(--m5)"/><circle cx="24" cy="${cy}" r="12" style="fill:var(--m3);stroke:var(--m5)"/><circle cx="24" cy="${cy}" r="8" fill="#2b3036"/>`;
  if(Math.abs(d)<1)s+=`<circle cx="24" cy="${cy+2}" r="11" fill="rgba(0,0,0,.25)"/><circle cx="24" cy="${cy}" r="10.5" style="fill:var(--cap1);stroke:var(--m5)"/><circle cx="21" cy="${cy-3}" r="3.5" fill="#fff" opacity=".8"/>`;
  else s+=`<path d="M19 ${cy}L15 ${ty}a9 9 0 0 ${d>0?0:1} 18 0L29 ${cy}Z" transform="translate(3,2)" fill="rgba(0,0,0,.22)"/><path d="M19 ${cy}L15 ${ty}a9 9 0 0 ${d>0?0:1} 18 0L29 ${cy}Z" style="fill:var(--cap1);stroke:var(--m5)" stroke-linejoin="round"/><path d="M20.5 ${cy+len*.15}L18 ${ty}" stroke="#fff" stroke-width="2.4" stroke-linecap="round" opacity=".85"/><path d="M17 ${ty+Math.sign(d)*3}h14" stroke="${c}" stroke-width="3" stroke-linecap="round"/>`;
  return `<svg class="lev" width="60" height="${h}" viewBox="0 0 60 ${h}" style="flex:none">${s}</svg>`;
}
const pbtn=(o)=>`<span class="pbtn ${o.on?'on':''} ${o.cls||''}" style="--c:${o.c||'var(--accent)'};${o.style||''}">${o.led?`<span class="led pled"></span>`:''}${o.icon?icon(o.icon,o.is||18):''}${o.t}${o.sub?`<small>${o.sub}</small>`:''}${o.midi?midiBadge(o.midi):''}</span>`;
// hardware position marker for soft takeover (drawn over the shared knob)
function hwMark(size,g,v){
  const c=size/2,R=c-3.500,pt=(t)=>{const a=(135+270*t)*Math.PI/180;return [(c+R*Math.cos(a)).toFixed(2),(c+R*Math.sin(a)).toFixed(2)]},p=pt(g),q=pt(v);
  return `<svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}" style="position:absolute;left:0;top:0"><path d="M${p[0]} ${p[1]}A${R} ${R} 0 0 1 ${q[0]} ${q[1]}" stroke="var(--ink)" stroke-width="2" stroke-dasharray="2 5" fill="none" stroke-linecap="round"/><circle cx="${p[0]}" cy="${p[1]}" r="6" fill="var(--m0)" stroke="var(--ink)" stroke-width="2.500"/></svg>`;
}
const kbox=(o)=>`<span class="kbox"><span class="kt">${o.t}</span><span style="position:relative;display:block">${knob({size:o.size||84,v:o.v,color:o.c,mod:o.mod})}${o.ghost!=null?hwMark(o.size||84,o.ghost,o.v):''}</span><span class="cval">${o.text}</span>${o.midi?midiBadge(o.midi):''}</span>`;

// ---------- looper ----------
const SCOL={rec:'var(--rec)',play:'var(--ok)',dub:'var(--accent)',stop:'var(--ink3)',empty:'var(--m5)'};
const SNAME={rec:'Recording',play:'Playing',dub:'Overdub',stop:'Stopped',empty:'Empty'};
function ring(sz,cyc,col,sw,segs,bg){
  const c=sz/2,r=c-sw/2-1,q=Math.min(.9999,cyc||0),a=q*2*Math.PI;
  let g=`<circle cx="${c}" cy="${c}" r="${r}" stroke="var(--m4)" stroke-width="${sw}" fill="none"/>`;
  if(q>0)g+=`<path d="M${c} ${c-r}A${r} ${r} 0 ${q>.5?1:0} 1 ${(c+r*Math.sin(a)).toFixed(2)} ${(c-r*Math.cos(a)).toFixed(2)}" stroke="${col}" stroke-width="${sw}" fill="none"/>`;
  for(let i=0;i<(segs||0);i++){const t=i/segs*2*Math.PI,s=Math.sin(t),k=Math.cos(t),r1=r-sw/2-1,r2=r+sw/2+1;g+=`<path d="M${(c+r1*s).toFixed(2)} ${(c-r1*k).toFixed(2)}L${(c+r2*s).toFixed(2)} ${(c-r2*k).toFixed(2)}" stroke="${bg||'var(--m1)'}" stroke-width="${i%4===0?3:1.500}"/>`}
  return g;
}
function slotRing(s,sz,sw,bg){
  const c=sz/2,ri=c-sw-7,col=SCOL[s.st],lit=s.st==='rec'||s.st==='play'||s.st==='dub',k=sz/116;
  let ic;
  if(s.st==='rec')ic=`<circle cx="${c}" cy="${c}" r="${13*k}" fill="#fff"/>`;
  else if(s.st==='empty')ic=`<circle cx="${c}" cy="${c}" r="${11*k}" fill="none" stroke="var(--rec)" stroke-width="${2.500*k}"/>`;
  else if(s.st==='play')ic=`<path d="M${c-9*k} ${c-15*k}v${30*k}l${24*k} ${-15*k}z" fill="#fff"/>`;
  else if(s.st==='dub')ic=`<circle cx="${c}" cy="${c}" r="${7*k}" fill="#fff"/><circle cx="${c}" cy="${c}" r="${15*k}" fill="none" stroke="#fff" stroke-width="${3*k}"/>`;
  else ic=`<rect x="${c-11*k}" y="${c-11*k}" width="${22*k}" height="${22*k}" rx="${3*k}" fill="var(--ink3)"/>`;
  return `<svg width="${sz}" height="${sz}" viewBox="0 0 ${sz} ${sz}" style="display:block;flex:none">${ring(sz,s.st==='empty'?0:s.cyc,col,sw,s.st==='empty'?0:(s.beats||8),bg)}<circle cx="${c}" cy="${c+2}" r="${ri}" fill="rgba(10,14,20,.3)"/><circle cx="${c}" cy="${c}" r="${ri}" fill="${lit?col:'url(#kcap)'}" stroke="${lit?'rgba(0,0,0,.3)':'var(--m5)'}" stroke-width="1"/>${lit?`<circle cx="${c}" cy="${c}" r="${ri-2.500}" fill="none" stroke="rgba(255,255,255,.3)" stroke-width="1.500"/>`:''}${ic}</svg>`;
}
function slotWave(s,i,w,h){
  if(s.st==='empty')return '<span class="none">no loop yet</span>';
  const f=s.wfrac==null?1:s.wfrac;
  return `<div style="width:${f*100}%;overflow:hidden">${wave(s.seed||i*7+3,w,h,s.kind||'gtr',`color-mix(in srgb,${s.c||C.orange} 80%,var(--ink))`,s.hits)}</div><span class="ph" style="left:${(s.wfrac==null?s.cyc:f)*100}%"></span>`;
}
// s:{n,st,cyc,bar,vol,db,half,dbl,rev,kind,seed,hits,midi,c,target,wfrac,beats}
function slotStrip(s,i,o){
  o=o||{};const e=s.st==='empty';
  return `<div class="slot ${e?'empty':''} ${s.target?'target':''}" style="--c:${e?'var(--m5)':(s.c||C.orange)};--sc:${SCOL[s.st]}">
    <div class="sh"><span class="sn">${i+1}</span><b>${e?'Empty':s.n}</b><span class="grow"></span>${s.target?`<span style="color:var(--sel)">${icon('pedal',13)}</span>`:''}</div>
    <span class="smidi">${midiBadge(s.midi)}</span>
    ${slotRing(s,o.ring||130,o.rsw||10)}
    <span class="sstate">${s.stl||SNAME[s.st]}</span>
    <span class="sbar">${s.bar||(e?'press to record':'')}</span>
    <div class="swave">${slotWave(s,i,o.ww||132,o.wh||50)}</div>
    <div class="srow"><span class="btn sm">${icon('stop',10)}Stop</span><span class="btn sm">Clear</span><span class="btn sm">${icon('undo',10)}Undo</span></div>
    <div class="srow"><span class="btn sm ${s.half?'lit':''}">1/2x</span><span class="btn sm ${s.dbl?'lit':''}">2x</span><span class="btn sm ${s.rev?'lit':''}">Rev</span></div>
    <div class="svol">${icon('out',12)}${hfader(e?.7:s.vol,62,e?C.grey:(s.c||C.orange))}<span class="mono" style="font-size:10.500px;width:34px;text-align:right">${e?'0.0':s.db}</span></div>
  </div>`;
}

// ---------- routing matrix ----------
// o:{rows:[{n,c,empty}],cols:[{n,c}],v:[[..]],cut:[[r,c]],rw,hh}
function matrix(o){
  const cut=(o.cut||[]).map(x=>x.join(','));
  let h=`<div class="mxg" style="grid-template-columns:${o.rw||150}px repeat(${o.cols.length},1fr);grid-template-rows:${o.hh||34}px repeat(${o.rows.length},1fr)"><span></span>`;
  h+=o.cols.map(c=>`<span class="mxh" style="--c:${c.c}">${c.n}<i></i></span>`).join('');
  o.rows.forEach((r,ri)=>{
    h+=`<span class="mxr ${r.empty?'empty':''}" style="--c:${r.c||C.orange}"><span class="sn">${ri+1}</span>${r.empty?'empty':r.n}</span>`;
    o.cols.forEach((c,ci)=>{const v=o.v[ri][ci];
      h+=`<span class="mx ${v>0?'on':''} ${r.empty?'dis':''}" style="--c:${c.c};--p:${Math.round(22+v*68)}%;${v>0?`color:${v>=.45?'#fff':'var(--ink)'}`:''}">${v>0?Math.round(v*100):(o.dots===false?'':'-')}${cut.includes(ri+','+ci)?`<span class="cut">${icon('scissors',o.big?13:10)}</span>`:''}</span>`});
  });
  return h+'</div>';
}

// ---------- loop station view (Flow B) ----------
const LS_COLS=[{n:'Dub echo',c:C.teal},{n:'Filter sweep',c:C.blue},{n:'Crushed',c:C.pink},{n:'Dry',c:C.grey}];
const chainLevel=(o)=>`<div class="row" style="gap:8px;align-self:stretch;white-space:nowrap"><span class="cap">Chain level</span>${hfader(o.lv==null?.72:o.lv,o.lw||120,o.c)}<span class="mono">${o.lvT||'-3.0 dB'}</span><span class="msb"><i class="m">M</i><i class="s">S</i><i class="b">B</i></span></div>`;
function chainPanel(o){
  return `<div class="lsp chain" style="--c:${o.c}"><div class="ch"><span class="gi">${icon('group',15)}</span><b>${o.n}</b><span class="chip">${o.mods}</span>${o.note?`<span class="chip c" style="--c:${C.yellow}">${o.note}</span>`:''}<span class="grow"></span><span class="btn sm">Open group</span></div>
    <div class="cbody"><div class="col grow" style="gap:14px;align-items:center;min-width:0">${o.body}${chainLevel(o)}</div><div class="row" style="gap:5px;align-items:stretch;align-self:center">${mscale(o.mh||236)}${vu2(o.l,o.r,o.mh||236,10)}</div></div>
    <div class="row" style="gap:5px;height:22px;margin-top:8px;white-space:nowrap;overflow:hidden"><span class="cap">Fed by</span>${o.fed.length?o.fed.map(f=>chip(f[0],f[1])).join(''):`<span class="dim">${o.none||'nothing yet - send a loop here from the matrix'}</span>`}</div></div>`;
}
function loopStation(s){
  const rows=s.slots.map(x=>({n:x.n,c:x.c,empty:x.st==='empty'}));
  const ch=s.chains,fed=(ci)=>s.slots.map((x,i)=>s.matrix[i][ci]>0&&x.st!=='empty'?[`${i+1} ${x.n} ${Math.round(s.matrix[i][ci]*100)}%`,x.c||C.orange]:null).filter(Boolean);
  const K=(t,v,text,c,midi,ghost)=>kbox({t,v,text,c,midi,ghost,size:104});
  return `<div class="lsv metal">
  <div style="display:grid;grid-template-columns:236px 1fr 372px;gap:12px;height:456px;flex:none">
    <div class="col" style="gap:12px;min-height:0">
      <div class="lsp" style="--c:${C.red};flex:1;justify-content:space-between"><div class="cl"><span class="cn">Input</span><span class="grow"></span><span class="chip">${icon('mic',10)}Sound card in 1</span></div>
        <div class="row" style="gap:12px;align-items:stretch"><div class="row" style="gap:5px;align-items:stretch">${mscale(128)}${vu2(s.input.l,s.input.r,128,11)}</div>
          <div class="col" style="gap:6px;justify-content:center;min-width:0"><b style="font-size:14px">Guitar in</b><span class="mono">${s.input.db} dB</span><span class="dim" style="font-size:10.500px;line-height:1.35">Latency allowed for<br><b class="mono" style="color:var(--ink)">5.3 ms</b> (automatic)</span></div></div>
        <div class="col" style="gap:2px">
          <div class="kv"><span>Monitor input</span>${sw(s.input.mon)}</div>
          <div class="kv"><span>Looper input</span>${field('Guitar in',{dd:1,w:104})}</div>
          <div class="kv"><span>Loop length</span>${field(s.input.len,{dd:1,w:104})}</div>
          <div class="kv"><span>Start / stop on</span>${field('Bar',{dd:1,w:104})}</div>
        </div></div>
      <div class="lsp" style="--c:${C.grey};flex:none"><div class="cl"><span class="cn">One-button pedal</span>${midiBadge('Pedal')}</div>
        <div class="pedal"><div class="pr"><span class="pl" style="width:auto">Each press steps through</span></div><div class="pr" style="gap:4px">${chip('record')}${icon('next',10)}${chip('play')}${icon('next',10)}${chip('overdub')}</div><div class="pr"><span class="pl">Double-press</span>${chip('stop')}<span style="width:auto;margin-left:10px;color:var(--ink3)">Hold</span>${chip('clear')}</div><div class="pr"><span class="pl">Pedal target</span>${chip(s.pedalTarget,C.orange)}</div></div></div>
    </div>
    <div class="slots">${s.slots.map((x,i)=>slotStrip(x,i)).join('')}</div>
    <div class="col" style="gap:12px;min-height:0">
      <div class="lsp" style="--c:${C.grey};flex:1.300"><div class="cl"><span class="cn">Tempo</span>${midiBadge('CC 14')}</div>
        <div class="row" style="gap:14px;flex:1"><div class="col grow" style="gap:9px"><div class="bpm"><small>${s.tempo.cap}</small><b>${s.tempo.bpm}<i>BPM</i></b></div>
          <div class="row" style="gap:6px"><span class="btn lg grow">Tap</span><span class="btn lg" style="padding:0 10px">${icon('minus',13)}Nudge</span><span class="btn lg" style="padding:0 10px">${icon('plus',13)}Nudge</span></div></div>
          ${knob({size:92,v:s.tempo.v,color:C.grey})}</div></div>
      <div class="lsp" style="--c:${C.violet};flex:1"><div class="cl"><span class="cn">Snapshots</span><span class="grow"></span><span class="dim">Fade</span>${field('1 bar',{dd:1,w:74})}</div>
        <div class="row" style="gap:7px;flex:1;align-items:stretch">${s.snaps.map((n,i)=>pbtn({t:n,sub:'Pad '+(13+i),on:i===s.snapOn,c:C.violet,style:'flex:1'})).join('')}</div></div>
      <div class="lsp" style="--c:${C.green};flex:1"><div class="cl"><span class="cn">Launch scenes</span><span class="grow"></span><span class="dim">start on the next bar</span></div>
        <div class="row" style="gap:7px;flex:1;align-items:stretch">${s.scenes.map((n,i)=>pbtn({t:n,sub:i===s.sceneOn?'playing':i===s.sceneQ?'next bar':'Pad '+(9+i),on:i===s.sceneOn,cls:i===s.sceneQ?'queued':'',c:C.green,style:'flex:1'})).join('')}</div></div>
    </div>
  </div>
  <div style="display:grid;grid-template-columns:520px 1fr 1fr 1fr 124px;gap:12px;flex:1;min-height:0">
    <div class="lsp" style="--c:${C.yellow}"><div class="cl"><span class="cn">Routing matrix</span><span class="dim">loops down, chains across</span><span class="grow"></span>${seg(['Buttons','Levels'],1)}${midiBadge('Pad grid')}</div>
      ${matrix({rows,cols:LS_COLS,v:s.matrix,cut:s.cut,rw:132,hh:30})}</div>
    ${chainPanel({n:'Dub echo',c:C.teal,mods:'Echo > Filter > Tape',note:ch.dub.note,none:ch.dub.none,l:ch.dub.l,r:ch.dub.r,fed:fed(0),lv:ch.dub.lv,lvT:ch.dub.lvT,body:`<div class="kn" style="align-self:stretch;flex:none">${K('Time',ch.dub.time,ch.dub.timeT,C.teal,'CC 21')}${K('Feedback',ch.dub.fb,ch.dub.fbT,C.teal,'CC 22',ch.dub.ghost)}${K('Mix',ch.dub.mix,ch.dub.mixT,C.teal,'CC 23')}</div>`})}
    ${chainPanel({n:'Filter sweep',c:C.blue,mods:'Filter > Phaser',l:ch.filt.l,r:ch.filt.r,fed:fed(1),lv:ch.filt.lv,lvT:ch.filt.lvT,body:`<div class="col" style="gap:5px;align-items:center">${xy({w:250,h:186,px:ch.filt.x,py:ch.filt.y,c:C.blue,touch:ch.filt.touch,trail:ch.filt.trail,corners:{tl:['Resonance','Y'],br:['Cutoff','X']}})}<span class="row" style="gap:8px;white-space:nowrap"><span class="mono">${ch.filt.xt}</span><span class="dim">-</span><span class="mono">${ch.filt.yt}</span>${midiBadge('CC 24 / 25')}</span></div>`})}
    ${chainPanel({n:'Crushed',c:C.pink,mods:'Bit crusher > Distortion',l:ch.crush.l,r:ch.crush.r,fed:fed(2),lv:ch.crush.lv,lvT:ch.crush.lvT,body:`<div class="kn" style="align-self:stretch;flex:none">${K('Bits',ch.crush.bits,ch.crush.bitsT,C.pink,'CC 26')}${K('Rate',ch.crush.rate,ch.crush.rateT,C.pink,'CC 27')}${K('Mix',ch.crush.mix,ch.crush.mixT,C.pink,'CC 28')}</div>`})}
    <div class="lsp" style="--c:${C.grey};align-items:center"><div class="cl" style="align-self:stretch"><span class="cn">Main out</span></div>
      <div class="row" style="gap:5px;align-items:stretch;flex:1">${mscale(250)}${vu2(s.out.l,s.out.r,250,14)}</div><span class="cval" style="margin-top:6px">${s.out.db} dB</span>
      <span class="row" style="gap:5px;margin-top:6px;font-size:10.500px;white-space:nowrap"><span class="led ${s.out.rec?'rec':''}"></span>${s.out.rec?'To file '+s.out.rec:'File rec off'}</span></div>
  </div></div>`;
}
const viewTabs=(names,on)=>names.map((n,i)=>`<span class="vtab ${i===on?'on':''}">${n}</span>`).join('')+`<span class="vtab">${icon('plus',12)}</span>`;
