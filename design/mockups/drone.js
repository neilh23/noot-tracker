// Drone drafts (F01 to F03): the small project they share, and the two pictures they share:
// the ruler of rates and the field of tones. Loaded after ui.js and mod.js.
const TEMPO=72,HZ1=TEMPO/60;                 // at 72 beats a minute, one beat a second is 1.2 Hz
const beatsOf=hz=>HZ1/hz;
const hzOf=beats=>HZ1/beats;
const beatsText=b=>b>=10?Math.round(b)+' beats':(Math.round(b*10)/10)+' beats';
const hzText=hz=>hz<.1?hz.toFixed(4).replace(/0$/,'')+' Hz':hz<10?hz.toFixed(3)+' Hz':hz.toFixed(1)+' Hz';
const T10='font-size="10" font-family="Montserrat"',M10='font-size="10.5" font-family="Inconsolata,monospace"';
const CAP9='font-size="9" font-family="Montserrat" font-weight="500" letter-spacing=".08em"';

function droneGraph(c,knobs){
  const mods=[
   {id:'drone',x:70,y:250,w:212,h:118,name:'Undertow',type:'source',icon:'wave',sub:'Drone',c,lvl:.55,cpu:'0.9',sel:true,knobs},
   {id:'verb',x:420,y:90,name:'Cathedral',type:'effect',sub:'Reverb',c:C.blue,lvl:.42,cpu:'4.2',knobs:[K('Size',.92),K('Damp',.55),K('Mix',.45)]},
   {id:'out',x:760,y:330,name:'Main out',type:'sink',sub:'Scarlett 4i4 - Out 1+2',c:C.grey,lvl:.6,cpu:'0.1',w:196,h:122,inY:62,
    body:`<div class="row" style="gap:10px">${vu2(.6,.56,52,7)}<div class="col" style="gap:2px"><span class="cap">Peak</span><b class="mono">-9.8 dB</b><span class="cap">Loudness</span><b class="mono">-21.0 LUFS</b></div></div>`},
  ];
  const links=[{a:'drone',b:'verb'},{a:'verb',b:'out'},{a:'drone',b:'out',label:'-9.0 dB'}];
  return {mods,links};
}

// the panel of the module: head, tabs and body
function droneInsp(c,o){
  const tabs=o.tabs.map((t,i)=>`<span class="${i===o.on?'on':''}">${icon(t[0],12)}${t[1]}</span>`).join('');
  return `<div class="insp" style="--c:${c}">
 <div class="ihead"><span style="color:${c}">${icon('wave',18)}</span><b style="font-size:15px">Undertow</b>${chip('Drone - source',c)}<span class="grow"></span>
   <span class="cap">Preset</span><span class="btn sm sq">${icon('chevL',11)}</span>${field(o.preset,{w:150,dd:1})}<span class="btn sm sq">${icon('chevR',11)}</span><span class="btn sm sq">${icon('save',12)}</span>
   <span class="sep"></span><span class="bigbtn">M</span><span class="bigbtn">S</span><span class="bigbtn">B</span></div>
 <div class="itabs">${tabs}<span class="grow" style="flex:1"></span><span style="padding:0 4px">${icon('tag',12)}${o.tagged}</span></div>
 <div class="ibody">${o.body}</div></div>`;
}
const nowStrip=inner=>`<div class="pcard" style="grid-column:1/3;flex-direction:row;align-items:center;gap:10px;padding:7px 10px;white-space:nowrap">${inner}<span class="grow"></span>${vu2(.55,.5,22,6)}<span class="col" style="gap:0"><span class="cap">Peak</span><b class="mono">-11.2 dB</b></span><span class="col" style="gap:0"><span class="cap">CPU</span><b class="mono">0.9 %</b></span></div>`;
const note=t=>`<span style="text-transform:none;letter-spacing:0;font-weight:300">${t}</span>`;
const card=(title,side,body,style)=>`<div class="pcard" style="${style||''}"><div class="cap row"><span>${title}</span><span class="grow"></span>${side?note(side):''}</div>${body}</div>`;

// The ruler of rates, from 0.001 Hz to 100 Hz, with what the ear hears in each range. Hz are
// above it, and under it the beats that one turn takes at the tempo of the song.
// A flag is {hz,label,c,row,spread,handle}: with a spread, the rates of the eight tones are drawn round it.
function ruler(W,H,flags){
  const L=12,R=W-12,top=20,bot=H-20,x=hz=>L+(Math.log10(hz)+3)/5*(R-L);
  let s='';
  [[.001,.05,'TIDE'],[.05,2,'SWELL'],[2,15,'TREMOR'],[15,100,'ROUGH']].forEach((b,i)=>{
    s+=`<rect x="${x(b[0])}" y="${top}" width="${x(b[1])-x(b[0])}" height="${bot-top}" fill="${i%2?'var(--well2)':'var(--well)'}"/>`;
    s+=`<text x="${(x(b[0])+x(b[1]))/2}" y="${bot-6}" text-anchor="middle" ${CAP9} fill="var(--ink4)">${b[2]}</text>`});
  s+=`<rect x="${L}" y="${top}" width="${R-L}" height="${bot-top}" rx="3" fill="none" stroke="var(--m4)"/>`;
  [[.001,'0.001'],[.01,'0.01'],[.1,'0.1'],[1,'1 Hz'],[10,'10'],[100,'100']].forEach((h,i)=>{
    s+=`<path d="M${x(h[0])} ${top-4}v${i&&i<5?bot-top+4:4}" stroke="var(--line2)"/><text x="${x(h[0])}" y="${top-7}" text-anchor="${i?i<5?'middle':'end':'start'}" ${M10} fill="var(--ink3)">${h[1]}</text>`});
  [[1024,'1024'],[256,'256'],[64,'64'],[16,'16'],[4,'4'],[1,'1 beat'],[.25,'1/4']].forEach(b=>{const h=hzOf(b[0]);
    s+=`<path d="M${x(h)} ${bot}v4" stroke="var(--m5)"/><text x="${x(h)}" y="${bot+15}" text-anchor="middle" ${M10} fill="var(--ink3)">${b[1]}</text>`});
  const off=[0,.09,-.06,.05,-.08,.06,-.04,0];
  flags.forEach(f=>{const fx=x(f.hz),fy=top+13+f.row*19;
    if(f.spread>1){const a=x(f.hz/f.spread),b=x(f.hz*f.spread);
      s+=`<path d="M${a} ${fy}H${b}" stroke="${f.c}" stroke-width="7" stroke-linecap="round" opacity=".22"/>`;
      for(let k=0;k<8;k++){const e=(k/7)*2-1+off[k],tx=x(f.hz*Math.pow(f.spread,e));s+=`<path d="M${tx} ${fy-4}v8" stroke="${f.c}" stroke-width="1.6"/>`}}
    s+=`<path d="M${fx} ${top}V${bot}" stroke="${f.c}" stroke-width="1.4" opacity=".35"/>`;
    s+=`<circle cx="${fx}" cy="${fy}" r="${f.handle?6:4}" fill="${f.c}" stroke="#fff" stroke-width="${f.handle?2:1.2}"/>`;
    const right=fx<W*.62;
    s+=`<text x="${fx+(right?10:-10)+(f.spread>1&&right?x(f.hz*f.spread)-fx:0)-(f.spread>1&&!right?fx-x(f.hz/f.spread):0)}" y="${fy+3.5}" text-anchor="${right?'start':'end'}" ${T10} font-weight="600" fill="${f.c}">${f.label}</text>`});
  return `<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" style="display:block">${s}</svg>`;
}

// The ratios of the eight tones to the root in each stack, from calm to tense.
const STACKS=[['one note',[.5,1,1,2,2,4,4,8]],['fifths',[.5,1,1.5,2,3,4,6,8]],['overtones',[1,2,3,4,5,6,7,8]],['minor',[1,6/5,3/2,2,12/5,3,4,24/5]],
  ['tritone',[1,16/15,45/32,3/2,2,32/15,45/16,4]],['swarm',[1,1.029,1.059,1.091,1.122,1.155,1.189,1.224]],['metal',[1,1.47,2.09,2.76,3.5,4.07,5.4,6.27]]];
// Where the eight tones are: `tension` and `light` from 0 to 1. Each is {p: octaves above the root, a: level, rx, ry: its orbit, ph: where on it}.
function tonesAt(tension,light,unrest,seed,scale){
  const at=tension*(STACKS.length-1),i=Math.min(STACKS.length-2,Math.floor(at)),f=at-i,r=rng(seed||7),sc=scale||1;
  return STACKS[i][1].map((a,k)=>{const p=Math.log2(a)*(1-f)+Math.log2(STACKS[i+1][1][k])*f;
    const tilt=Math.pow(2,-(.6*(1-light)+.04)*Math.max(0,p)),u=r(),v=r(),w=r();
    return {p,a:Math.max(.12,.94*tilt*(1-unrest*.55*u)),rx:(3+unrest*20*v)*sc,ry:(2+unrest*26*(1-u*.5))*sc,ph:w*6.283}});
}
// The field of tones: pitch across, level up. Frequency modulation moves a dot left and right,
// amplitude modulation moves it up and down, so each tone goes round an orbit.
// o: {light, sub, air, names, big, cut: the text of where the filter is, extra: more to draw}
function tonesField(W,H,T,o){o=o||{};
  const L=10,R=W-10,top=12,bot=H-20,p0=-1.5,p1=3.5,x=p=>L+(p-p0)/(p1-p0)*(R-L),y=a=>bot-a*(bot-top),c=o.c||C.teal;
  let s=`<rect x="${L}" y="${top-4}" width="${R-L}" height="${bot-top+4}" rx="4" fill="var(--well)" stroke="var(--m4)"/>`;
  ['C-0','C-1','C-2','C-3','C-4'].forEach((n,i)=>{const px=x(i-1);
    s+=`<path d="M${px} ${top-4}V${bot}" stroke="var(--line)" stroke-width="${i===1?1.6:.8}"/><text x="${px}" y="${bot+14}" text-anchor="middle" ${M10} fill="${i===1?'var(--ink)':'var(--ink3)'}" font-weight="${i===1?700:400}">${n}${i===1?' root':''}</text>`});
  // air: noise through a narrow filter on each tone
  if(o.air)T.forEach(t=>{s+=`<rect x="${x(t.p)-5}" y="${top-3}" width="10" height="${bot-top+2}" fill="${c}" opacity="${.05+.1*o.air}"/>`});
  // colour: the low-pass filter over the sum
  const pc=-.2+o.light*3.4,cx=x(pc),knee=`M${L+1} ${y(1)+2}H${cx}C${cx+40} ${y(1)+2} ${cx+60} ${y(.5)} ${cx+92} ${bot}`;
  if(cx<R-4)s+=`<path d="M${cx} ${y(1)+2}C${cx+40} ${y(1)+2} ${cx+60} ${y(.5)} ${Math.min(cx+92,R-1)} ${bot}H${R-1}V${top-3}H${cx}Z" fill="var(--m3)" opacity=".5"/>`;
  s+=`<path d="${knee}" fill="none" stroke="var(--ink3)" stroke-width="1.4" stroke-dasharray="5 3"/>`;
  s+=`<text x="${Math.min(cx+50,R-40)}" y="${top+9}" ${T10} fill="var(--ink3)">colour${o.cut?': '+o.cut:''}</text>`;
  // sub: one octave below the root
  if(o.sub){s+=`<path d="M${x(-1)} ${bot}V${y(o.sub)}" stroke="var(--ink2)" stroke-width="2"/><rect x="${x(-1)-5}" y="${y(o.sub)-5}" width="10" height="10" rx="2" fill="var(--ink2)" stroke="#fff" stroke-width="1.5"/><text x="${x(-1)+9}" y="${y(o.sub)+3}" ${T10} fill="var(--ink2)">sub</text>`}
  T.forEach((t,k)=>{const tx=x(t.p),ty=y(t.a),dx=tx+t.rx*Math.cos(t.ph),dy=ty+t.ry*Math.sin(t.ph);
    s+=`<path d="M${tx} ${bot}V${ty}" stroke="${c}" stroke-width="1" opacity=".45"/>`;
    s+=`<ellipse cx="${tx}" cy="${ty}" rx="${t.rx}" ry="${t.ry}" fill="${c}" fill-opacity=".1" stroke="${c}" stroke-width="1" opacity=".8"/>`;
    s+=`<circle cx="${tx+t.rx*Math.cos(t.ph+.7)}" cy="${ty+t.ry*Math.sin(t.ph+.7)}" r="${o.big?4:3}" fill="#fff" stroke="${c}" stroke-width="1.3"/>`;
    s+=`<circle cx="${dx}" cy="${dy}" r="${o.big?5:3.6}" fill="${c}" stroke="#fff" stroke-width="1.3"/>`;
    if(o.names)s+=`<text x="${tx}" y="${Math.max(top+6,ty-t.ry-7)}" text-anchor="middle" ${M10} fill="var(--ink3)">${k+1}</text>`});
  if(o.extra)s+=o.extra({x,y,L,R,top,bot,cx});
  return `<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" style="display:block">${s}</svg>`;
}
