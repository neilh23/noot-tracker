// Song editor builders (timeline, launcher). Loaded after ui.js.
const HW=224;
const shash=(s)=>{let h=7;for(let i=0;i<s.length;i++)h=(h*31+s.charCodeAt(i))>>>0;return h};
const dark=(p)=>`color-mix(in srgb,var(--c) ${p||72}%,#000)`;

// ---------- block displays ----------
// Pattern blocks: name (the default) | rhythm | hits | contour | roll | activity. Audio blocks default to the waveform, modulator and controller blocks to the curve.
let BLOCK_DISP='name';
const DISPLAYS=[['name','Name'],['rhythm','Rhythm strip'],['hits','Hit grid'],['contour','Contour'],['roll','Mini piano roll'],['activity','Activity bar'],['wave','Waveform'],['curve','Curve']];
// b.art: notes (default) | drum | mono | chords | arp | wave | curve | multi
// b.per = pattern length in bars (block repeats it), b.own = polymeter (own bar length in bars), b.fit=[n,m], b.vorder = variation order
// one pass of a pattern as [x, y, w]: fractions of the pattern length and of the pitch range
function patNotes(kind,r,b){
  const n=[],bars=b.per||b.l,add=(x,y,w)=>n.push([x,y,w]);
  if(kind==='drum'){const st=bars*8,sw=1/st,v=b.v||0;
    for(let i=0;i<st;i++){const q=i%8;
      if(v!==2&&(q===0||q===(v?3:5)||(q===7&&i%16===15)))add(i*sw,.8,sw*.8);
      if(v!==2&&(q===2||q===6))add(i*sw,.48,sw*.8);
      if(v===3){add(i*sw,.5,sw*.45);if(i>st/2)add(i*sw+sw/2,.5,sw*.4)}
      else if(v===1||q%2===0||r()>.6)add(i*sw,.14,sw*.5)}
  }else if(kind==='mono'){const st=bars*4,sw=1/st;let p=.6;
    for(let i=0;i<st;i++){if(i%4===0)p=.75-(.12*((i/4*3)%4));else if(r()>.45)p+=(r()-.5)*.35;p=Math.max(.12,Math.min(.9,p));if(r()>.2)add(i*sw,p,sw*(r()>.6?.95:.55))}
  }else if(kind==='chords'){const c=Math.max(1,Math.round(bars/2)),cw=1/c;
    for(let i=0;i<c;i++){const base=.7-((i*3)%4)*.09;[0,.16,.3,(i%2?.44:null)].forEach(d=>{if(d!=null)add(i*cw+cw*.03,base-d,cw*.92)})}
  }else if(kind==='arp'){const st=bars*8,sw=1/st;
    for(let i=0;i<st;i++){const ph=[.8,.58,.42,.24,.42,.58][i%6]+((i/8|0)%2?.06:0);if(r()>.08)add(i*sw,ph,sw*.6)}
  }else{const c=b.dens||Math.max(5,bars*4);for(let i=0;i<c;i++)add(r()*.94,r(),.03+r()*.1)}
  return n;
}
function patDraw(disp,notes,pw,h,col){
  const Y=(y)=>2+y*(h-6);
  if(disp==='rhythm'){const m=Math.min(h-4,22),y0=h/2+m/2,seen={};
    return notes.filter(n=>{const k=n[0].toFixed(3);if(seen[k])return false;seen[k]=1;return true}).map(n=>{const t=4+(.35+.65*Math.abs(Math.sin(n[0]*57.3+n[1]*9)))*(m-4);return `<rect x="${(n[0]*pw).toFixed(1)}" y="${(y0-t).toFixed(1)}" width="1.8" height="${t.toFixed(1)}" rx=".9"/>`}).join('')+`<path d="M0 ${y0+1.5}H${pw.toFixed(1)}" stroke="${col}" stroke-width="1" opacity=".5"/>`}
  if(disp==='contour'){const top={};notes.forEach(n=>{const k=n[0].toFixed(3);if(top[k]==null||n[1]<top[k][1])top[k]=n});
    const pts=Object.values(top).sort((a,b)=>a[0]-b[0]);if(!pts.length)return '';
    return `<path d="M${pts.map(n=>`${(n[0]*pw).toFixed(1)} ${Y(n[1]).toFixed(1)}H${((n[0]+n[2])*pw).toFixed(1)}`).join('L')}" fill="none" stroke="${col}" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/>`}
  if(disp==='activity'){const bins=Math.max(4,Math.round(pw/9)),c=new Array(bins).fill(0);notes.forEach(n=>{c[Math.min(bins-1,Math.floor(n[0]*bins))]++});const mx=Math.max(1,...c);
    return c.map((v,i)=>v?`<rect x="${(i*pw/bins).toFixed(1)}" y="2" width="${(pw/bins+.3).toFixed(1)}" height="${h-4}" opacity="${(.14+.62*v/mx).toFixed(2)}"/>`:'').join('')}
  return notes.map(n=>`<rect x="${(n[0]*pw).toFixed(1)}" y="${Y(n[1]).toFixed(1)}" width="${Math.max(2,n[2]*pw-.5).toFixed(1)}" height="${h>30?3:2}" rx="1"/>`).join('');
}
function blockArt(b,w,h,bar){
  const EMPTYART=`<svg class="bc" viewBox="0 0 ${w} ${h}"></svg>`;
  if((b.art==='wave'||b.art==='curve'||b.art==='multi')&&b.disp==='name')return EMPTYART;
  if(b.art==='wave'){const per=b.per||b.l,pw=per*bar,reps=Math.ceil(b.l/per-1e-6),p=wavePath(b.seed||shash(b.n||'w')%97+1,Math.round(pw),h,b.wk||'vox',b.hits||Math.max(2,Math.round(per*(b.hpb||1))));let g='';
    for(let k=0;k<reps;k++)g+=`<path transform="translate(${(k*pw).toFixed(1)})" d="${p}" fill="${dark(68)}"/>`+(k?`<path d="M${(k*pw).toFixed(1)} 0V${h}" stroke="${dark(55)}" stroke-width="1" opacity=".45"/>`:'');
    return `<svg class="bc" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">${g}</svg>`}
  if(b.art==='curve'||b.art==='multi'){
    const one=(kind,cyc,op,ph)=>{let p=[],n=Math.max(10,Math.floor(w/4));for(let i=0;i<=n;i++){const t=i/n;let y;
      if(kind==='ramp')y=h-3-t*(h-6);else if(kind==='down')y=3+t*(h-6);
      else if(kind==='steps'){const k=Math.floor(t*(cyc||8));y=3+(((k*37+(ph||0)*11)%5)/4)*(h-6)}
      else if(kind==='hold'){const k=Math.floor(t*(cyc||4));y=(k+(ph||0))%2?4:h-4}
      else if(kind==='hand'){y=h/2-(Math.sin(t*6.283*(cyc||1.3)+(ph||0))*.55+Math.sin(t*6.283*(cyc||1.3)*2.7+(ph||0)*2)*.25)*(h/2-3)}
      else y=h/2-Math.sin(t*6.283*(cyc||2)+(ph||0))*(h/2-3);
      p.push(`${(t*w).toFixed(1)} ${y.toFixed(1)}`)}
      if(kind==='steps'||kind==='hold'){let q=[p[0]];for(let i=1;i<p.length;i++){const a=p[i-1].split(' '),c=p[i].split(' ');if(a[1]!==c[1])q.push(`${c[0]} ${a[1]}`);q.push(p[i])}p=q}
      return `<path d="M${p.join('L')}" fill="none" stroke="${dark(70)}" stroke-width="1.5" opacity="${op||1}" vector-effect="non-scaling-stroke" stroke-linejoin="round"/>`};
    const cs=b.art==='multi'?(b.curves||[['hand',1.2,1,0],['steps',6,.6,2],['ramp',1,.45,0]]):[[b.curve,b.cyc,1,0]];
    return `<svg class="bc" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">${cs.map(c=>one(c[0],c[1],c[2],c[3])).join('')}</svg>`}
  const disp=b.disp||BLOCK_DISP,kind=b.art||'notes',ord=b.vorder,arts={};
  const per=b.own||b.per||b.l,pw=per*bar,reps=Math.ceil(b.l/per-1e-6);let s='',ln='';
  for(let k=0;k<reps;k++){const vn=ord?ord[k%ord.length]:0;
    if(disp!=='name'){if(!arts[vn])arts[vn]=patDraw(disp,patNotes(kind,rng(shash((b.n||'x')+kind+vn)),ord&&kind==='drum'?Object.assign({},b,{v:vn-1}):b),pw,h,dark(70));
      s+=`<g transform="translate(${(k*pw).toFixed(1)})">${arts[vn]}</g>`}
    if(k>0)ln+=`<path d="M${(k*pw).toFixed(1)} 0V${h}" stroke="${dark(60)}" stroke-width="1" opacity="${b.own?.55:.4}" ${b.own?'stroke-dasharray="2 2"':''}/>`;
    if(ord)ln+=`<rect x="${(k*pw+2).toFixed(1)}" y="${h-14}" width="17" height="12" rx="3" fill="var(--m0)" opacity=".85"/><text x="${(k*pw+10.5).toFixed(1)}" y="${h-4.5}" text-anchor="middle" font-size="9" font-weight="600" font-family="Montserrat" fill="${dark(45)}">#${vn}</text>`}
  if(b.align)for(let x=b.align*bar;x<w-1;x+=b.align*bar)ln+=`<path d="M${x.toFixed(1)} 0V${h}" stroke="${dark(40)}" stroke-width="1.6"/><path d="M${(x-3.5).toFixed(1)} 0h7l-3.500 4z" fill="${dark(40)}"/>`;
  if(b.fit){const bw=bar*(b.fit[1]/4)/b.fit[0];for(let x=0;x<w;x+=bw)ln+=`<path d="M${x.toFixed(1)} ${h}v-${Math.round(x/(bw*b.fit[0]))*bw*b.fit[0]===x?6:4}" stroke="${dark(45)}" stroke-width="1.2"/>`}
  return `<svg class="bc" viewBox="0 0 ${w} ${h}" fill="${dark(70)}">${s}${ln}</svg>`;
}
const pie=(v,size)=>{const R=size/2-1,c=size/2;return `<svg class="pie" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}"><circle cx="${c}" cy="${c}" r="${R}" fill="var(--m0)" stroke="${dark(70)}"/><path d="M${c} ${c}V${c-R}A${R} ${R} 0 ${v>.5?1:0} 1 ${(c+R*Math.sin(v*6.283)).toFixed(2)} ${(c-R*Math.cos(v*6.283)).toFixed(2)}Z" fill="var(--c)"/></svg>`};
function block(b,bar,h){
  const w=b.l*bar-2;
  return `<div class="blk ${b.sel?'sel':''} ${b.cls||''}" style="left:${((b.s-1)*bar+1).toFixed(1)}px;width:${w.toFixed(1)}px;--c:${b.c}"><span class="bn">${b.linked?icon('link',9):''}${b.warn?`<span class="bw">${icon('warn',10)}</span>`:''}<span class="bt">${b.n||''}</span>${b.tag?`<span class="btag">${b.tag}</span>`:''}</span>${blockArt(b,w,b.bare?h-2:h-16,bar)}${b.cycle!=null?`<span class="cyc">${pie(b.cycle,14)}</span>`:''}</div>`;
}
function lane(l,bar){
  const h=l.h||46;
  return `<div class="tlrow ${l.cls||''}" style="height:${h}px;--c:${l.c||C.grey}"><div class="tlh">${l.indent?`<span style="width:${l.indent}px;flex:none"></span>`:''}<span class="sw8"></span>${l.fold!=null?`<span class="dim">${icon(l.fold?'chevR':'chevD',11)}</span>`:''}<span style="color:color-mix(in srgb,var(--c) 70%,var(--ink))">${icon(l.icon||'wave',13)}</span><span class="col grow" style="gap:1px;min-width:0"><span class="nm">${l.name}</span>${h>36&&l.ty?`<span class="ty">${l.ty}</span>`:''}</span>${l.hx||''}${l.ms===false?'':`<span class="msb"><i class="m ${l.mute?'on':''}">M</i><i class="s ${l.solo?'on':''}">S</i></span>`}</div>
    <div class="tlg">${(l.blocks||[]).map(b=>block(Object.assign({c:l.c,disp:l.disp},b),bar,h-6)).join('')}${l.html||''}</div></div>`;
}
function ruler(bars,bar,from,every){from=from||1;every=every||(bar>=36?1:4);let s='';for(let i=0;i<bars;i++){const n=from+i;const major=(n-1)%every===0;s+=`<span class="rul ${major?'':'minor'}" style="left:${(i*bar).toFixed(1)}px">${n}</span>`}return s}
const flag=(barPos,bar,t)=>`<span class="flag" style="left:${((barPos-1)*bar).toFixed(1)}px">${t}</span>`;
function tlRuler(o){return `<div class="tlrow ruler" style="height:26px"><div class="tlh"><span class="cap grow">Bars</span><span class="dim mono" style="font-size:10.5px">${o.note||''}</span></div><div class="tlg">${ruler(o.bars,o.bar,o.from,o.every)}${(o.flags||[]).map(f=>flag(f[0],o.bar,f[1])).join('')}${o.html||''}</div></div>`}
function tlSections(secs,bar,o){o=o||{};return `<div class="tlrow meta" style="height:24px"><div class="tlh">${icon('tag',12)}<span class="nm grow">Sections</span><span class="btn sm sq ghost">${icon('plus',11)}</span></div><div class="tlg">${secs.map(s=>`<span class="sect ${s[4]||''}" style="left:${((s[0]-1)*bar+1).toFixed(1)}px;width:${(s[1]*bar-2).toFixed(1)}px;--c:${s[3]||C.grey}">${s[2]}</span>`).join('')}${o.html||''}</div></div>`}
// pts: [[bar,bpm]], sigs: [[bar,'4/4']]
function tlTempo(pts,sigs,bar,bars,o){o=o||{};const lo=Math.min(...pts.map(p=>p[1])),hi=Math.max(...pts.map(p=>p[1])),H=26,y=(v)=>hi===lo?15:19-(v-lo)/(hi-lo)*10;let d='',lab='';
  pts.forEach((p,i)=>{const x=(p[0]-1)*bar,nx=(i+1<pts.length?pts[i+1][0]-1:bars)*bar;d+=`${i?'L':'M'}${x.toFixed(1)} ${y(p[1])}L${nx.toFixed(1)} ${y(p[1])}`;lab+=`<span class="tpl" style="left:${(x+3).toFixed(1)}px;top:${y(p[1])<14?12:1}px">${p[1].toFixed(2)}${p[2]?` <i>${p[2]}</i>`:''}</span>`});
  return `<div class="tlrow meta" style="height:${H}px"><div class="tlh">${icon('clock',12)}<span class="nm grow">Tempo / signature</span><span class="btn sm sq ghost">${icon('plus',11)}</span></div><div class="tlg"><svg style="position:absolute;inset:0;width:100%;height:100%"><path d="${d}" fill="none" stroke="var(--accent)" stroke-width="1.6"/>${pts.map(p=>`<circle cx="${((p[0]-1)*bar).toFixed(1)}" cy="${y(p[1])}" r="3" fill="var(--m0)" stroke="var(--accent)" stroke-width="1.6"/>`).join('')}</svg>${lab}${sigs.map(s=>`<span class="sigc" style="left:${((s[0]-1)*bar+(s[2]||64)).toFixed(1)}px">${s[1]}</span>`).join('')}${o.html||''}</div></div>`}
// chords: [[bar,len,name,roman,cls]]; o.keys: [[bar,len,'A minor']] draws the key in force above the chords, and each key change
function tlChords(ch,bar,o){o=o||{};const K=o.keys;return `<div class="tlrow meta chrow" style="height:${o.h||(K?50:34)}px"><div class="tlh">${icon('piano',13)}<span class="col grow" style="gap:0"><span class="nm">Chord track</span></span>${chip('Key: '+(o.key||'A minor'),null,'blue')}</div><div class="tlg">${(K||[]).map((k,i)=>`<span class="keyr ${i?'chg':''}" style="left:${((k[0]-1)*bar+1).toFixed(1)}px;width:${(k[1]*bar-2).toFixed(1)}px">${i?'Key change: ':'Key: '}${k[2]}</span>`).join('')}${ch.map(c=>`<span class="chd ${c[4]||''}" style="left:${((c[0]-1)*bar+1).toFixed(1)}px;width:${(c[1]*bar-2).toFixed(1)}px;${K?'top:19px;':''}">${(c[4]||'').includes('out')?`<span style="color:var(--warn)">${icon('warn',11)}</span>`:''}${c[2]}${c[3]&&c[1]*bar>50?`<small>${c[3]}</small>`:''}</span>`).join('')}${o.html||''}</div></div>`}
// overview strip: rows of [colour,[[start,len],...]]
function tlOverview(rows,total,vp){const W=1712,rh=Math.min(4,Math.floor(26/rows.length));return `<div class="tlrow meta ovr" style="height:38px"><div class="tlh">${icon('eye',12)}<span class="nm grow">Overview</span><span class="dim mono" style="font-size:10.5px">${total} bars</span></div><div class="tlg" style="background-image:none"><svg style="position:absolute;inset:4px 0;width:100%;height:30px" viewBox="0 0 ${W} 30" preserveAspectRatio="none">${rows.map((r,i)=>r[1].map(b=>`<rect x="${((b[0]-1)/total*W).toFixed(1)}" y="${(i*(rh+1)+1)}" width="${(b[1]/total*W-1).toFixed(1)}" height="${rh}" rx="1" fill="${r[0]}"/>`).join('')).join('')}</svg><span class="ovp" style="left:${((vp[0]-1)/total*100).toFixed(2)}%;width:${(vp[1]/total*100).toFixed(2)}%"></span></div></div>`}
// o:{bar,rows:[html],phead:barPos,loop:[start,end],extra}
function timeline(o){const x=(p)=>(HW+(p-1)*o.bar).toFixed(1);
  return `<div class="tl" style="--bar:${o.bar}px">${o.rows.join('')}<div class="tlfill"><div class="tlh">${o.fillh||''}</div><div class="tlg">${o.fill||''}</div></div>${(o.foot||[]).join('')}${o.loop?`<div class="loopr" style="left:${x(o.loop[0])}px;width:${((o.loop[1]-o.loop[0])*o.bar).toFixed(1)}px"><span class="lpt">${icon('loop',10)}Loop</span></div>`:''}${o.phead?`<div class="phead" style="left:${x(o.phead)}px"></div>`:''}${o.extra||''}</div>`}
function songBar(o){o=o||{};return `<div class="wbar"><span class="ttl">Song editor</span>${seg(['Timeline','Launcher'],o.view||'Timeline')}<span class="sep"></span>${o.tools||`<span class="row" style="gap:6px"><span class="dim">Snap</span>${field('Bar',{icon:'magnet',dd:1,w:84})}</span>${seg([icon('target',11)+'Select','Draw',icon('scissors',11)+'Split'],0)}<span class="btn sm">${icon('plus',12)}Section</span><span class="btn sm">${icon('plus',12)}Marker</span><span class="btn sm">Insert time</span><span class="btn sm ${o.loopOn?'on':''}">${icon('loop',12)}Loop region ${kbd('L')}</span><span class="sep"></span><span class="row" style="gap:6px"><span class="dim">Blocks</span>${field(o.disp||'Name',{icon:'eye',dd:1,w:o.dispw||96,focus:o.dispOpen})}</span>`}<span class="grow"></span>${o.right||''}${o.nozoom?'':`<span class="sep"></span><span class="btn sm sq">${icon('minus',12)}</span><span class="mono">${o.zoom||'100%'}</span><span class="btn sm sq">${icon('plus',12)}</span><span class="btn sm">Fit</span>`}</div>`}

// bigger preview shown when pointing at a block, whatever the display. o:{x,y,w,h,b,disp,meta,foot}
function blockPeek(o){const w=o.w||300,h=o.h||84,b=Object.assign({s:1,disp:o.disp||'roll'},o.b);
  return `<div class="peek" style="left:${o.x}px;top:${o.y}px;width:${w+20}px;--c:${b.c}"><div class="row" style="gap:6px;white-space:nowrap"><span class="sw8"></span><b>${b.n}</b><span class="grow"></span><span class="dim">${o.meta||''}</span></div><div class="pv" style="height:${h}px">${blockArt(b,w,h,w/b.l)}</div>${o.foot?`<div class="dim" style="font-size:10.5px;white-space:nowrap">${o.foot}</div>`:''}</div>`}

// mini keyboard: lit = pitch classes (strong), soft = pitch classes (key notes), o:{oct,kw,kh,root}
function miniKeys(lit,soft,o){o=o||{};const oct=o.oct||2,kw=o.kw||10,kh=o.kh||34,W=[0,2,4,5,7,9,11],B=[[1,0],[3,1],[6,3],[8,4],[10,5]];let s='';
  for(let k=0;k<oct;k++){W.forEach((pc,i)=>{const on=lit.includes(pc),sf=soft&&soft.includes(pc);s+=`<rect x="${(k*7+i)*kw+.5}" y=".5" width="${kw-1}" height="${kh-1}" rx="1.5" fill="${on?'var(--accent)':sf?'var(--accent2)':'var(--m0)'}" stroke="var(--m5)" stroke-width="1"/>`})}
  for(let k=0;k<oct;k++){B.forEach(b=>{const on=lit.includes(b[0]),sf=soft&&soft.includes(b[0]);s+=`<rect x="${(k*7+b[1]+1)*kw-kw*.3}" y=".5" width="${kw*.6}" height="${kh*.6}" rx="1" fill="${on?'var(--accent)':sf?'#b98a66':'var(--ink2)'}" stroke="${on?'#a34a10':'var(--ink)'}" stroke-width="1"/>`})}
  return `<svg width="${oct*7*kw+1}" height="${kh+1}" viewBox="0 0 ${oct*7*kw+1} ${kh+1}" style="display:block">${s}</svg>`}

// ---------- Low Tide arrangement (flow A), used by a11 and a15 ----------
function lowTide(o){
  o=o||{};const bar=26.5,BARS=64;
  const L=(n,s,l,x)=>Object.assign({n,s,l},x||{});
  const drums=[L('Hats only',5,4,{art:'drum',v:2,linked:1}),L('Beat',9,8,{art:'drum',per:2,vorder:[1,1,1,2],tag:'plays #1 #1 #1 #2'}),L('Beat #1',17,4,{art:'drum',linked:1,per:2}),L('Beat #1',21,3,{art:'drum',linked:1,per:2}),L('Fill',24,1,{art:'drum',v:3,linked:1}),L('Build roll',25,4,{art:'drum',v:3}),L('Beat #2',29,4,{art:'drum',v:1,linked:1,per:2}),L('Beat #2',33,4,{art:'drum',v:1,linked:1,per:2}),L('Hats only',37,4,{art:'drum',v:2,linked:1}),L('Beat',41,8,{art:'drum',per:2,vorder:[1,1,1,2],tag:'plays #1 #1 #1 #2'}),L('Beat #1',49,3,{art:'drum',linked:1,per:2}),L('Fill',52,1,{art:'drum',v:3,linked:1}),L('Beat #2',53,8,{art:'drum',v:1,linked:1,per:2}),L('Hats only',61,4,{art:'drum',v:2,linked:1})];
  const brk=[L('Break chop',25,4,{art:'notes',dens:22,linked:1}),L('Break chop',29,8,{art:'notes',dens:22,per:4,linked:1}),L('Break chop',53,8,{art:'notes',dens:22,per:4,linked:1})];
  const bass=[L('Bass #1',9,8,{art:'mono',linked:1}),L('Bass #1',17,8,{art:'mono',linked:1}),L('Bass rise',25,4,{art:'mono'}),L('Bass #2',29,8,{art:'mono',linked:1}),L('Bass #1',41,8,{art:'mono',linked:1}),L('Bass #1',49,4,{art:'mono',linked:1,per:8}),L('Bass #2',53,8,{art:'mono',linked:1}),L('Bass out',61,4,{art:'mono'})];
  const pad=[L('Intro swell',1,8,{art:'chords',linked:1}),L('Verse #1',9,8,{art:'chords',linked:1,per:4,sel:o.sel!==false}),L('Verse #1',17,8,{art:'chords',linked:1,per:4}),L('Chorus',29,8,{art:'chords',warn:1,linked:1}),L('Break chords',37,4,{art:'chords'}),L('Verse #1',41,8,{art:'chords',linked:1,per:4}),L('Verse #2',49,4,{art:'chords'}),L('Chorus',53,8,{art:'chords',warn:1,linked:1}),L('Intro swell',61,4,{art:'chords',linked:1,per:8})];
  const lead=[L('Riff 7/8',11,14,{art:'arp',own:.875,per:.875,align:7,linked:1,tag:'7/8 - lines up every 7 bars',cycle:.62}),L('Hook',29,8,{art:'arp',warn:1,per:4,linked:1}),L('Riff 7/8',41,7,{art:'arp',own:.875,per:.875,linked:1,tag:'7/8',cycle:.2}),L('Hook',53,8,{art:'arp',warn:1,per:4,linked:1})];
  const perc=[L('Conga 3:4',29,8,{art:'notes',dens:5,per:1,fit:[3,4],tag:'fit 3:4',cycle:.45,linked:1}),L('Conga 3:4',45,8,{art:'notes',dens:5,per:1,fit:[3,4],tag:'fit 3:4',linked:1}),L('Conga 3:4',53,8,{art:'notes',dens:5,per:1,fit:[3,4],tag:'fit 3:4',linked:1})];
  const vox=[L('vox_verse1_take3.flac',9,16,{art:'wave',hpb:.8}),L('vox_chorus_dbl.flac',29,8,{art:'wave',hpb:1.2,linked:1}),L('vox_verse2_take1.flac',41,12,{art:'wave',hpb:.7}),L('vox_chorus_dbl.flac',53,8,{art:'wave',hpb:1.2,linked:1})];
  const lfo=[L('Slow sweep',9,16,{art:'curve',cyc:2,linked:1}),L('Build ramp',25,4,{art:'curve',curve:'ramp'}),L('Wobble 1/4',29,8,{art:'curve',cyc:8,linked:1}),L('Slow sweep',41,12,{art:'curve',cyc:1.5,linked:1}),L('Wobble 1/4',53,8,{art:'curve',cyc:8,linked:1})];
  const ctl=[L('Mix take 2 - 6 controllers',21,20,{art:'multi',curves:[['hand',.9,1,0],['steps',7,.6,1],['ramp',1,.45,0],['hold',5,.5,1]]}),L('Outro fade',57,8,{art:'multi',curves:[['down',1,1,0],['hand',.6,.5,2]]})];
  const echo=[L('',21,4,{}),L('',33,8,{}),L('',57,8,{})];
  const hx=(t)=>`<span class="chip" style="height:16px;padding:0 6px;font-size:10px">${t}</span>`;
  const secs=[[1,8,'Intro','#7b858f'],[9,16,'Verse 1','#5b7ea8'],[25,4,'Build','#b8961a'],[29,8,'Chorus','#c9573f'],[37,4,'Break','#2a9d99'],[41,12,'Verse 2','#5b7ea8'],[53,8,'Chorus 2','#c9573f'],[61,4,'Outro','#7b858f']];
  const V=(s)=>[[s,2,'Am','i'],[s+2,2,'F','VI'],[s+4,2,'C','III'],[s+6,2,'G','VII']];
  const Ch=(s,now)=>[[s,2,'F','VI'],[s+2,2,'G','VII',now?'now':''],[s+4,2,'Am','i'],[s+6,2,'E','V','out']];
  // the last chorus goes up a tone: a key change at bar 53, made with "move the chords too"
  const Ch2=(s)=>[[s,2,'G','VI'],[s+2,2,'A','VII'],[s+4,2,'Bm','i'],[s+6,2,'F#','V','out']];
  const chords=[...V(1),...V(9),...V(17),[25,2,'F','VI'],[27,2,'G','VII'],...Ch(29,o.playing),[37,4,'Am','i'],...V(41),[49,2,'Am','i'],[51,2,'F','VI'],...Ch2(53),[61,4,'Bm','i']];
  // o.lane={'Bass':{disp:'contour',h:64}} overrides a lane, o.key overrides the chord track options
  const LN=(x)=>lane(Object.assign(x,(o.lane||{})[x.name]),bar);
  const rows=[
    tlRuler({bars:BARS,bar,flags:[[9,'Vox in'],[29,'Drop'],[57,'Last chorus']],note:'64 bars - 2:03'}),
    tlSections(secs,bar),
    tlTempo([[1,124],[29,126],[37,124],[53,126]],[[1,'4/4',52]],bar,BARS),
    tlChords(chords,bar,Object.assign({key:'A minor',keys:[[1,52,'A minor'],[53,12,'B minor - up a tone, chords moved too']]},o.chordOpt)),
    LN({name:'Drums',ty:'Group - hit grid',icon:'group',c:C.orange,h:82,disp:'hits',fold:false,blocks:drums,hx:`<span class="btn sm sq ${o.tip?'on':''}">${icon('split',12)}</span>`}),
    LN({name:'Break',ty:'Beat slicer',c:C.brown,h:46,blocks:brk}),
    LN({name:'Bass',ty:'Simple synth',c:C.blue,h:46,blocks:bass,hx:hx('Shift')}),
    LN({name:'Pad',ty:'Simple synth',c:C.violet,h:46,blocks:pad,hx:hx('Smart')}),
    LN({name:'Lead',ty:'Arp -> synth',c:C.green,h:46,blocks:lead,hx:hx('Smart')}),
    LN({name:'Perc',ty:'Sample player',c:C.yellow,h:46,blocks:perc}),
    LN({name:'Vox',ty:'Long file player',c:C.pink,h:86,icon:'mic',blocks:vox}),
    LN({name:'LFO 1',ty:'Modulator -> Pad cutoff',c:C.pink,h:62,icon:'sine',fold:false,blocks:lfo}),
    LN({name:'Controllers: Mix',ty:'Recorded controller moves',c:'#5f6f8a',h:68,icon:'sliders',fold:false,blocks:ctl,ms:false,hx:`<span class="btn sm sq ghost">${icon('eye',12)}</span>`}),
    LN({name:'Echo',c:C.teal,h:24,icon:'fx',fold:true,blocks:echo,cls:'folded',hx:'<span class="dim" style="font-size:10px">3 blocks</span>'}),
  ];
  const foot=[tlOverview([[C.orange,drums.map(b=>[b.s,b.l])],[C.blue,bass.map(b=>[b.s,b.l])],[C.violet,pad.map(b=>[b.s,b.l])],[C.green,lead.map(b=>[b.s,b.l])],[C.pink,vox.map(b=>[b.s,b.l])]],64,[1,64])];
  return {bar,rows,foot};
}
