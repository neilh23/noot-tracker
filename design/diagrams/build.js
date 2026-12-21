#!/usr/bin/env node
// Builds the architecture diagrams as SVG files next to this script.
// Usage: node build.js
const fs=require('fs'),path=require('path');
const FONT="Inter,'Noto Sans','DejaVu Sans',Helvetica,Arial,sans-serif";
const C={ink:'#1e2329',dim:'#4e5761',line:'#7a848e',audio:'#3d4854',note:'#2f9a5c',ctl:'#7b5fd0',data:'#2a76c6',rt:'#e0661a'};
// box and zone colours: [fill, border]
const FILL={plain:['#ffffff','#aeb4bb'],rt:['#fdeede','#e0661a'],ui:['#e6f0fb','#2a76c6'],work:['#eef0f2','#8c949d'],store:['#e7f4ea','#2f9a5c'],ext:['#f1ebfb','#7b5fd0'],io:['#fdf6d8','#b89b1f'],off:['#f6f7f8','#c6cbd0']};
// arrow kinds: [colour, width, dash]
const KIND={audio:[C.audio,2.4],note:[C.note,1.9],ctl:[C.ctl,1.9,'6 3'],data:[C.data,1.6],plain:[C.line,1.6],dash:[C.line,1.6,'5 4']};
const esc=s=>String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
const wrap=(s,max)=>{const out=[];for(const para of String(s).split('\n')){let line='';for(const w of para.split(' ')){if(line&&(line+' '+w).length>max){out.push(line);line=w}else line=line?line+' '+w:w}out.push(line)}return out};
const rpath=(pts,r=7)=>{let d=`M${pts[0][0]} ${pts[0][1]}`;
  for(let i=1;i<pts.length-1;i++){const a=pts[i-1],b=pts[i],c=pts[i+1];
    const l1=Math.hypot(b[0]-a[0],b[1]-a[1])||1,l2=Math.hypot(c[0]-b[0],c[1]-b[1])||1,rr=Math.min(r,l1/2,l2/2);
    d+=` L${b[0]-(b[0]-a[0])/l1*rr} ${b[1]-(b[1]-a[1])/l1*rr} Q${b[0]} ${b[1]} ${b[0]+(c[0]-b[0])/l2*rr} ${b[1]+(c[1]-b[1])/l2*rr}`}
  const e=pts[pts.length-1];return d+` L${e[0]} ${e[1]}`};

function diagram(W,H,title,sub){
  const L={zone:[],box:[],edge:[],top:[]},B={};
  const center=s=>Array.isArray(s)?{x:s[0],y:s[1]}:(b=>({x:b.x+b.w/2,y:b.y+b.h/2}))(B[/^[^.:]+/.exec(s)[0]]);
  const pt=(spec,o)=>{
    if(Array.isArray(spec))return{x:spec[0],y:spec[1],s:spec[2]};
    const m=/^([^.:]+)(?:\.([lrtb]))?(?::([\d.]+))?$/.exec(spec),b=B[m[1]];
    if(!b)throw new Error('no box '+spec);
    const c={x:b.x+b.w/2,y:b.y+b.h/2},f=m[3]==null?.5:+m[3];
    const s=m[2]||(Math.abs(o.x-c.x)>Math.abs(o.y-c.y)?(o.x>c.x?'r':'l'):(o.y>c.y?'b':'t'));
    return s==='l'?{x:b.x,y:b.y+b.h*f,s}:s==='r'?{x:b.x+b.w,y:b.y+b.h*f,s}:s==='t'?{x:b.x+b.w*f,y:b.y,s}:{x:b.x+b.w*f,y:b.y+b.h,s};
  };
  const d={
    box(id,x,y,w,h,t,s,k='plain',o={}){
      const [f,st]=FILL[k],fs=o.fs||11.5,lh=fs+3.5,pad=10;
      const tl=t?wrap(t,Math.floor((w-2*pad)/(13*0.6))):[],sl=s?wrap(s,Math.floor((w-2*pad)/(fs*0.565))):[];
      const th=tl.length*17,total=th+sl.length*lh;
      if(!h)h=pad+total+pad-2;
      B[id]={x,y,w,h};
      let g=`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="7" fill="${f}" stroke="${st}" stroke-width="${o.bold?2.2:1.2}"${o.dash?' stroke-dasharray="5 4"':''}/>`;
      let ty=o.center?y+(h-total)/2+12:y+pad+11;
      const ax=o.center?x+w/2:x+pad,an=o.center?'middle':'start';
      tl.forEach((l,i)=>g+=`<text x="${ax}" y="${ty+i*17}" font-size="13" font-weight="600" fill="${C.ink}" text-anchor="${an}">${esc(l)}</text>`);
      ty+=th;
      sl.forEach((l,i)=>g+=`<text x="${ax}" y="${ty+i*lh}" font-size="${fs}" fill="${C.dim}" text-anchor="${an}">${esc(l)}</text>`);
      if(o.n!=null)g+=`<circle cx="${x+2}" cy="${y+2}" r="11" fill="${C.ink}"/><text x="${x+2}" y="${y+6}" font-size="11.5" font-weight="700" fill="#fff" text-anchor="middle">${o.n}</text>`;
      L.box.push(g);return d;
    },
    zone(x,y,w,h,label,k,lx=13){
      const [f,st]=FILL[k];
      L.zone.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="11" fill="${f}" fill-opacity=".6" stroke="${st}" stroke-opacity=".75" stroke-width="1.2"/><text x="${x+lx}" y="${y+20}" font-size="11" font-weight="700" letter-spacing=".04em" fill="${C.ink}">${esc(label)}</text>`);
      return d;
    },
    // a, b: 'id', 'id.r', 'id.r:.3' (side and position along it) or [x,y]
    edge(a,b,o={}){
      const p0=pt(a,center(b)),p1=pt(b,center(a));let pts;
      if(o.via)pts=[[p0.x,p0.y],...o.via,[p1.x,p1.y]];
      else if(!p0.s&&!p1.s)pts=[[p0.x,p0.y],[p1.x,p1.y]];
      else{
        const h0='lr'.includes(p0.s||'x'),h1='lr'.includes(p1.s||'x');
        if(h0&&h1){const m=o.mid??(p0.x+p1.x)/2;pts=Math.abs(p0.y-p1.y)<1?[[p0.x,p0.y],[p1.x,p1.y]]:[[p0.x,p0.y],[m,p0.y],[m,p1.y],[p1.x,p1.y]]}
        else if(!h0&&!h1){const m=o.mid??(p0.y+p1.y)/2;pts=Math.abs(p0.x-p1.x)<1?[[p0.x,p0.y],[p1.x,p1.y]]:[[p0.x,p0.y],[p0.x,m],[p1.x,m],[p1.x,p1.y]]}
        else pts=h0?[[p0.x,p0.y],[p1.x,p0.y],[p1.x,p1.y]]:[[p0.x,p0.y],[p0.x,p1.y],[p1.x,p1.y]];
      }
      const [col,sw,dash]=KIND[o.kind||'plain'],n=pts.length;
      const back=(p,q)=>{const l=Math.hypot(p[0]-q[0],p[1]-q[1])||1;return[p[0]+(q[0]-p[0])/l*5,p[1]+(q[1]-p[1])/l*5]};
      const draw=pts.map(p=>p.slice());draw[n-1]=back(pts[n-1],pts[n-2]);if(o.both)draw[0]=back(pts[0],pts[1]);
      const mk=`m${(o.kind||'plain')}`;
      L.edge.push(`<path d="${rpath(draw)}" fill="none" stroke="${col}" stroke-width="${sw}"${dash?` stroke-dasharray="${dash}"`:''} stroke-linejoin="round" marker-end="url(#${mk})"${o.both?` marker-start="url(#${mk})"`:''}/>`);
      // label and queue mark sit on the longest segment
      let bi=0,bl=-1;for(let i=0;i<n-1;i++){const l=Math.hypot(pts[i+1][0]-pts[i][0],pts[i+1][1]-pts[i][1]);if(l>bl){bl=l;bi=i}}
      const mx=(pts[bi][0]+pts[bi+1][0])/2,my=(pts[bi][1]+pts[bi+1][1])/2,horiz=Math.abs(pts[bi][1]-pts[bi+1][1])<1;
      if(o.q){let g='';for(let i=0;i<5;i++)g+=`<rect x="${mx-27.5+i*11}" y="${my-7}" width="11" height="14" fill="#fff" stroke="${col}" stroke-width="1.2"/>`;L.top.push(g)}
      if(o.label){
        const lx=o.lp?o.lp[0]:horiz?mx:mx+(o.la==='end'?-8:8),ly=o.lp?o.lp[1]:horiz?my-(o.q?12:6):my+4;
        const an=o.la||(o.lp||horiz?'middle':'start');
        L.top.push(`<text x="${lx}" y="${ly}" font-size="11" fill="${C.ink}" text-anchor="${an}" stroke="${o.bg||'#fff'}" stroke-width="4" stroke-linejoin="round" paint-order="stroke">${esc(o.label)}</text>`);
      }
      return d;
    },
    text(x,y,s,o={}){
      const fs=o.size||12,lines=o.w?wrap(s,Math.floor(o.w/(fs*0.565))):String(s).split('\n');
      lines.forEach((l,i)=>L.top.push(`<text x="${x}" y="${y+i*(fs+4)}" font-size="${fs}" font-weight="${o.weight||400}" fill="${o.fill||C.dim}" text-anchor="${o.anchor||'start'}">${esc(l)}</text>`));
      return d;
    },
    chip(x,y,t,col=C.audio){
      const w=12+t.length*6.2;
      L.top.push(`<rect x="${x-w/2}" y="${y-8}" width="${w}" height="16" rx="8" fill="${col}" stroke="#fff" stroke-width="1.5"/><text x="${x}" y="${y+3.5}" font-size="9.5" font-weight="700" fill="#fff" text-anchor="middle">${esc(t)}</text>`);
      return d;
    },
    raw(s){L.top.push(s);return d},
    svg(){
      const mk=Object.entries(KIND).map(([k,v])=>`<marker id="m${k}" viewBox="0 0 9 8" markerUnits="userSpaceOnUse" markerWidth="9" markerHeight="8" refX="4" refY="4" orient="auto-start-reverse"><path d="M0 0 L9 4 L0 8 z" fill="${v[0]}"/></marker>`).join('');
      return `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" font-family="${FONT}">
<defs>${mk}<pattern id="hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="7" height="7" fill="#fdeede"/><line x1="0" y1="0" x2="0" y2="7" stroke="${C.rt}" stroke-width="2" stroke-opacity=".55"/></pattern></defs>
<rect width="${W}" height="${H}" fill="#fff"/>
<text x="30" y="34" font-size="19" font-weight="700" fill="${C.ink}">${esc(title)}</text>
<text x="30" y="55" font-size="12.5" fill="${C.dim}">${esc(sub)}</text>
${[...L.zone,...L.box,...L.edge,...L.top].join('\n')}
</svg>\n`;
    }
  };
  return d;
}
// a row of boxes that share y, width and style; chained with arrows when opt.chain is an arrow kind
const row=(d,pre,items,x0,y,w,h,step,k,o={})=>{
  items.forEach((b,i)=>d.box(pre+i,x0+i*step,y,w,h,b[0],b[1],b[2]||k,Object.assign({},o,b[3])));
  if(o.chain)for(let i=0;i<items.length-1;i++)d.edge(pre+i+'.r',pre+(i+1)+'.l',{kind:o.chain});
};

const D={};

D['01-layers']=()=>{
  const d=diagram(1400,790,'Layers and crates','Each layer only uses the layers below it. Real-time code lives in the orange box and in the modules it runs.');
  d.zone(30,74,1340,122,'User interface - noot-ui (draws and collects input, decides nothing)','ui');
  row(d,'ui',[['Song editor','timeline, launcher'],['Module editor','graph, mixer view'],['Pattern editor','tracker, piano roll'],['Controller editor','views, performance mode'],['Settings','audio, MIDI, keys, look, live'],['Shared panels','browser, sample editor, help, command search']],50,104,205,78,219);
  d.zone(30,232,1340,122,'Application core - noot-app (no drawing, no real-time code)','work');
  row(d,'ap',[['Commands and keys','every action has an id, a name, a key and a context'],['View models','what each screen shows, as plain data'],['Session','document, selection, history, transactions'],['Engine controller','compiles the document into plans; fades and swaps them'],['Background jobs','decode, analyse, peaks, autosave, render, scan']],52,262,248,78,262);
  d.zone(30,390,380,140,'Model','store');
  d.box('doc',44,420,172,96,'noot-doc','the project document: modules, links, patterns, song, controllers');
  d.box('mus',224,420,172,96,'noot-music','scales, keys, chords, smart transpose (pure functions)');
  d.zone(424,390,380,140,'Files','io');
  d.box('sto',438,420,172,96,'noot-storage','project file, history, snapshots, samples, format versions');
  d.box('ren',618,420,172,96,'noot-render','song to file: passes, tails, trim, dither, encoders');
  d.zone(818,390,552,140,'Sound engine','rt');
  d.box('eng',834,420,254,96,'noot-engine','real-time: song clock, sequencer, graph, links, meters');
  d.box('dsp',1100,420,254,96,'noot-dsp','filters, oscillators, envelopes, delays, resampling');
  d.zone(30,566,974,166,'Module interface - noot-module-api (fixed, versioned C ABI)','ext');
  row(d,'mo',[['Built-in modules','noot-modules: sources, effects, sinks, modulators. Compiled in.'],['Drop-in modules','one file each in the modules folder, loaded at run time'],['Plugin adapters','noot-plugins: CLAP, VST3 and LV2 plugins wrapped as modules'],['Scanner and bridge','a separate process: scans plugins, can isolate a risky one']],46,598,226,116,238);
  d.zone(1018,566,352,166,'Platform - noot-io','off');
  [['Audio backend',1030,598],['MIDI in and out',1198,598],['Link, JACK transport',1030,642],['Files, paths, fonts',1198,642],['Plugin windows',1030,686],['Thread priority',1198,686]].forEach((b,i)=>d.box('pl'+i,b[1],b[2],160,36,null,b[0],'plain',{center:1}));
  d.edge([400,196],[400,232],{label:'commands'});
  d.edge([1000,232],[1000,196],{label:'view models',kind:'dash'});
  d.edge([220,354],[220,390],{label:'transactions'});
  d.edge([614,354],[614,390],{label:'document snapshots'});
  d.edge([960,354],[960,390],{label:'plans, parameter changes'});
  d.edge([1240,390],[1240,354],{label:'meters, playhead',kind:'dash'});
  d.edge([900,530],[900,566],{label:'process()'});
  d.edge([1194,566],[1194,530],{label:'audio callback'});
  d.text(30,764,'Linux first. For Windows and macOS only noot-io changes; nothing above it holds a system detail.');
  return d;
};

D['02-threads']=()=>{
  const d=diagram(1400,716,'Threads and the queues between them','Only the orange box is real-time. Everything that crosses its border is a fixed-size ring with one writer and one reader, or an atomic value.');
  d.box('drv',590,74,220,44,null,'Sound card driver','io',{center:1,fs:13});
  d.zone(460,140,480,470,'Real-time','rt');
  d.box('cb',490,170,420,300,'Audio thread: the callback','1. Take the new plan, commands and MIDI from the rings\n2. Split the block into chunks (up to 64 frames)\n3. For each chunk: song clock, sequencer, controllers, modulators, graph, sinks\n4. Publish meters, playhead and CPU time\n5. Hand retired objects to the collector\n\nNever waits. Never allocates. Never touches disk.','plain',{bold:1,fs:12});
  d.box('wk',490,490,420,100,'Real-time worker threads (big projects)','Modules in one level of the graph do not depend on each other. Workers take them one at a time from a shared counter and run them side by side.');
  d.edge([660,118],[660,170],{kind:'audio',label:'input block',lp:[650,133],la:'end'});
  d.edge([740,170],[740,118],{kind:'audio',label:'output block',lp:[750,133],la:'start'});
  d.edge([700,470],[700,490],{both:1,label:'one level at a time'});
  d.box('ev',40,170,300,50,'Window event thread','note keys go straight to the engine','ui');
  d.box('ui',40,238,300,88,'UI thread','draws at screen rate, runs commands, edits the document','ui');
  d.box('ctl',40,342,300,60,'Engine controller','compiles plans, prepares new modules','work');
  d.box('col',40,418,300,52,'Collector','frees retired plans and modules','work');
  d.box('jobs',40,500,300,90,'Background jobs','decode, analyse, waveform peaks, autosave, render, plugin scan','work');
  d.edge('ev.r','cb.l:.083',{q:1,label:'notes',kind:'note'});
  d.edge('ui.r:.27','cb.l:.307',{q:1,label:'commands',kind:'data'});
  d.edge('cb.l:.44','ui.r:.727',{label:'meters, events',kind:'dash'});
  d.edge('ctl.r','cb.l:.673',{q:1,label:'plans',kind:'data'});
  d.edge('cb.l:.913','col.r',{q:1,label:'retired objects'});
  d.edge([100,220],[100,238],{label:'other events'});
  d.edge([100,326],[100,342],{label:'new document'});
  d.edge('ui.l','jobs.l',{via:[[20,282],[20,545]],both:1});
  d.text(40,606,'jobs and results travel on ordinary channels',{size:11});
  [['min','MIDI in thread','stamps the time on every message','io'],['mout','MIDI out thread','sends on time: notes, clock, lights','io'],['rd','Disk reader','long files: reads ahead of the playhead','io'],['wr','Disk writer','file sink, takes, loops: writes pages','io'],['an','Analysis thread','spectrum, loudness and scope from a tap','work']]
    .forEach((b,i)=>d.box(b[0],1060,170+i*62,300,52,b[1],b[2],b[3]));
  d.edge('min.l','cb.r:.087',{q:1,label:'MIDI in',kind:'note'});
  d.edge('cb.r:.293','mout.l',{q:1,label:'MIDI out',kind:'note'});
  d.edge('rd.l','cb.r:.5',{q:1,label:'audio read ahead',kind:'audio'});
  d.edge('cb.r:.707','wr.l',{q:1,label:'filled pages',kind:'audio'});
  d.edge('cb.r:.913','an.l',{q:1,label:'tap',kind:'audio'});
  d.box('br',1060,500,300,90,'Plugin bridge process (optional)','an isolated plugin runs here; its audio crosses in shared memory','ext',{dash:1});
  d.edge('wk.r:.55','br.l',{both:1,label:'shared memory'});
  d.box('rules',30,630,1340,62,'Rules inside the orange box','No locks, no memory allocation, no system calls, no loop without a fixed limit. Debug builds trap any allocation on these threads, and CI runs the engine under that trap.','rt');
  return d;
};

D['03-audio-callback']=()=>{
  const d=diagram(1400,830,'Inside one audio callback','One block of sound, for example 256 frames at 48 kHz = 5.3 ms. Dark arrows carry audio, green arrows carry notes, violet arrows carry control values.');
  d.box('in',40,80,230,62,'Sound card input','one block from the driver','io');
  d.box('s1',330,80,300,62,'Take what is waiting','new plan, commands, MIDI in: all from rings','plain',{n:1});
  d.box('s2',690,80,300,62,'Split the block into chunks','up to 64 frames; a cut at each loop point and tempo change','plain',{n:2});
  d.box('out',1130,80,230,62,'Sound card output','one block to the driver','io');
  d.edge('s1.r','s2.l');
  d.zone(30,170,1340,560,'For each chunk (about 1.3 ms of sound)','rt',44);
  d.box('s3',56,206,220,92,'Song clock','advance by frames x tempo; note the tick range of this chunk; wrap at the loop end','plain',{n:3});
  d.box('s4',306,206,290,92,'Sequencer','timeline blocks and launcher clips: events inside the tick range become note, command and parameter events with a sample offset','plain',{n:4});
  d.box('s6',660,206,300,92,'Parameter slots','base value (last writer) + modulation, kept in range, then smoothed into a ramp across the chunk','plain',{n:6});
  d.box('s5',1024,206,300,92,'Controllers and learn map','MIDI CC and screen moves become parameter values: cross-fader, viewport and switch blends, soft takeover','plain',{n:5});
  d.edge('s2.b','s3.t',{via:[[840,156],[166,156]]});
  d.edge('s3.r','s4.l');
  d.edge('s4.r','s6.l',{kind:'ctl'});
  d.edge('s5.l','s6.r',{kind:'ctl'});
  d.zone(56,330,950,370,'Graph, in compiled order','work',28);
  d.raw(`<circle cx="58" cy="332" r="11" fill="${C.ink}"/><text x="58" y="336" font-size="11.5" font-weight="700" fill="#fff" text-anchor="middle">7</text>`);
  d.text(330,384,'Each module is handed its input buffers, its events with sample offsets, its parameter ramps, the song clock and the tuning. It writes its output buffers, and note or control outputs if it has any.',{w:350,size:11.5});
  d.box('mod',716,372,270,84,'Modulators','LFO, envelope follower, random, step sequencer: one value pair per chunk','ext');
  d.box('src',80,520,200,120,'Sources','synths, samplers, looper, clip player, sound card input');
  d.box('lk1',316,520,180,120,'Links','gate, limiter or compressor, volume and pan, line-up delay, then summed');
  d.box('fx',532,520,200,120,'Effects and groups','filters, delays, routing matrix; side-chain inputs');
  d.box('lk2',768,520,180,120,'Links','the same stages on every audio link');
  d.edge('src.r','lk1.l',{kind:'audio'});d.edge('lk1.r','fx.l',{kind:'audio'});d.edge('fx.r','lk2.l',{kind:'audio'});
  d.edge('mod.t:.5','s6.b:.637',{kind:'ctl',label:'control values',bg:'#fdeede'});
  d.edge('s6.b:.15',[705,330],{kind:'ctl',label:'parameter ramps',la:'end',bg:'#fdeede'});
  d.edge('s4.b:.15','src.t:.9',{kind:'note',via:[[349.5,316],[260,316]],label:'note and command events',lp:[268,486],la:'start',bg:'#f3f4f5'});
  d.edge([44,142],'src.l',{kind:'audio',via:[[44,580]]});
  d.text(52,160,'input audio',{size:11,fill:C.ink});
  d.box('s9',1040,372,284,96,'Publish','meters, playhead, CPU time and gate states as atomics; recorded notes and moves into the events ring','plain',{n:9});
  d.box('sk',1040,500,284,160,'Sinks','Main out: copied into the output block. Cue out: a second output pair. File sink: filled pages to the disk writer. Visualisers: a tap ring to the analysis thread.','plain',{n:8});
  d.edge('lk2.r','sk.l:.5',{kind:'audio'});
  d.edge('sk.r:.5','out.b:.94',{kind:'audio',via:[[1346,580]]});
  d.text(1338,160,'output audio',{size:11,fill:C.ink,anchor:'end'});
  d.box('s10',330,752,300,56,'Return retired objects','the old plan and removed modules go to the collector ring','plain',{n:10});
  d.text(690,770,'The whole callback must finish well inside the block time. Its worst recent time, as a share of the block time, is shown on screen as "dropout risk".',{w:660,size:11.5});
  return d;
};

D['04-graph']=()=>{
  const d=diagram(1400,790,'Audio through the graph','An example close to "Low Tide". Modules in the same level do not depend on each other, so they can run on different cores.');
  ['Level 0','Level 1','Level 2','Level 3','Level 4'].forEach((l,i)=>d.zone(30+i*270,96,i===4?260:250,446,l,'off'));
  const N=(id,lv,y,t,s,k)=>d.box(id,52+lv*270,y,206,50,t,s,k);
  N('kick',0,130,'Kick','drum synth');N('snare',0,190,'Snare','drum synth');N('hats',0,250,'Hats','sample player');
  N('bass',0,330,'Bass','simple synth');N('pad',0,410,'Pad','simple synth');N('lfo',0,476,'LFO 1','modulator','ext');
  N('dbus',1,190,'Drum bus','compressor');N('bcomp',1,330,'Bass comp','look-ahead: 48 frames late');N('pfilt',1,410,'Pad filter','low pass');
  N('space',2,470,'Space','group: echo + reverb');
  N('master',3,280,'Master','limiter');
  N('mout',4,280,'Main out','shows "1.0 ms made up"','io');
  const A={kind:'audio'};
  d.edge('kick.r:.3','dbus.l:.25',{...A,mid:300});d.edge('snare.r','dbus.l',A);d.edge('hats.r','dbus.l:.75',{...A,mid:300});
  d.edge('kick.r:.75','bcomp.l:.25',{...A,mid:276,label:'side-chain',lp:[282,318],la:'start',bg:'#f6f7f8'});
  d.edge('bass.r','bcomp.l',A);d.edge('pad.r','pfilt.l',A);
  d.edge('lfo.r','pfilt.b',{kind:'ctl',label:'cutoff',bg:'#f6f7f8'});
  d.edge('dbus.r','master.l:.16',{...A,mid:846});
  d.edge('bcomp.r','master.l:.4',{...A,mid:814});
  d.edge('pfilt.r:.3','master.l:.62',{...A,mid:830});
  d.edge('pfilt.r:.75','space.l',{...A,mid:560});
  d.edge('space.r','master.l:.84',{...A,mid:846});
  d.edge('master.r','mout.l',A);
  d.chip(288,275,'G');d.chip(560,480,'G');d.chip(690,215,'D');d.chip(690,425,'D');d.chip(822,495,'D');
  d.raw(`<line x1="52" y1="566" x2="92" y2="566" stroke="${C.audio}" stroke-width="2.4"/><line x1="200" y1="566" x2="240" y2="566" stroke="${C.ctl}" stroke-width="1.9" stroke-dasharray="6 3"/>`);
  d.text(100,570,'audio link',{size:11.5}).text(248,570,'control link',{size:11.5});
  d.chip(354,566,'G').text(368,570,'link gate switched on',{size:11.5});
  d.chip(540,566,'D').text(554,570,'line-up delay added by the compiler, so every path into Master arrives together (48 frames here)',{size:11.5});
  d.zone(30,596,1340,170,'Inside one audio link, always in this order','work');
  row(d,'st',[['Source output','the buffer the upstream module wrote'],['Gate','optional; opens and shuts with a short fade'],['Limiter or compressor','optional'],['Volume and pan','smoothed, so a move never clicks'],['Line-up delay','only where paths differ in latency'],['Added into the input','the destination sums all its links']],48,628,200,76,221,'plain',{chain:'audio'});
  d.text(48,728,'A stage that is switched off is left out of the compiled link, so it costs nothing. A source that is silent marks its buffer as silent, and the link is skipped.',{size:11.5});
  d.text(48,746,'A side-chain is just a second input port on the module. Feedback is refused unless the loop passes through an input that a module has declared as delayed.',{size:11.5});
  return d;
};

D['05-edit-to-sound']=()=>{
  const d=diagram(1400,700,'From an edit to a sound','The audio thread never sees the document. It is handed a finished plan and swaps to it between two chunks.');
  d.zone(30,74,1340,170,'UI thread','ui');
  row(d,'e',[['Key, mouse or MIDI','an action is picked through the key map, a menu or command search'],['Command','an id and its arguments, from the command registry'],['Transaction','a few primitive operations on the document; each one records its inverse'],['New document','a new root. Unchanged parts are shared, not copied. The old root stays valid.'],['History step','label, time, operations and inverses. Undo applies the inverses.']],48,106,236,118,262,'plain',{chain:'plain'});
  d.zone(30,264,1340,170,'Engine controller (worker thread)','work');
  d.box('c1',48,296,236,118,'Compare','old root against new root, by pointer. Only the parts that changed are rebuilt.');
  d.box('c2',310,296,330,118,'Compile','Graph plan: order, levels, link stages, line-up delays. Sequencer data: merged variations, sorted events, pitch maps. Control map: controllers, learn map, keyboard splits.');
  d.box('c3',666,296,280,118,'Prepare','create and warm up new modules, load samples, size buffers. All memory is taken here.');
  d.box('c4',972,296,236,118,'Plan message','one pointer to a plan that will never change');
  d.box('b1',1232,296,120,118,'Other readers','the screen, background save and autosave get the same root');
  d.edge('c1.r','c2.l');d.edge('c2.r','c3.l');d.edge('c3.r','c4.l');
  d.edge('e3.b:.3','c1.t',{via:[[905,254],[166,254]],kind:'data',label:'new root',lp:[540,250]});
  d.edge('e3.b:.8','b1.t',{via:[[1023,254],[1292,254]],kind:'data'});
  d.zone(30,454,1340,150,'Audio thread','rt');
  d.box('a0',48,486,236,98,'Fade out','links and modules being removed ramp down first, over a few ms');
  d.box('a1',310,486,300,98,'Swap','at the next chunk boundary: one pointer exchange. Module state carries over.','plain',{bold:1});
  d.box('a2',636,486,280,98,'Fade in','new links ramp up from silence');
  d.box('a3',942,486,266,98,'Retire','the old plan and removed modules go to the collector, off this thread');
  d.edge('a0.r','a1.l');d.edge('a1.r','a2.l');d.edge('a2.r','a3.l');
  d.edge('c1.b','a0.t',{kind:'data',label:'command ring: fade',lp:[176,447],la:'start'});
  d.edge('c4.b','a1.t',{via:[[1090,444],[460,444]],kind:'data',label:'plan ring',lp:[780,440]});
  d.box('fast',30,620,1340,58,'Fast path: a knob drag skips all of this','The new value goes straight to the audio thread through the command ring and is smoothed there. The document is updated too, and the whole drag becomes one history step when the mouse is released.','plain',{bold:1});
  return d;
};

D['06-sequencer']=()=>{
  const d=diagram(1400,750,'From the song clock to note events','The heavy work is done ahead of time on a worker thread. The audio thread only reads sorted lists and small tables.');
  d.zone(30,74,430,650,'Built ahead of time (worker thread)','work');
  d.box('p1',48,108,394,64,'Pattern and its variations','cells, overwrites, left-out notes');
  d.box('p2',48,196,394,64,'Merge','each variation = the original cells with its overwrites on top');
  d.box('p3',48,284,394,84,'Expand','delay column, swing and groove, retrigger, cut and slide commands, fit ratio (N beats in the time of M)');
  d.box('p4',48,392,394,64,'Event list per variation','sorted by time, in song ticks from the loop start','plain',{bold:1});
  d.box('p5',48,500,394,64,'Chord track and key changes','regions: start tick, chord, key');
  d.box('p6',48,588,394,84,'Pitch maps','one small table per (pattern follow settings, region), filled by the smart transpose function in noot-music','plain',{bold:1});
  d.edge('p1.b','p2.t');d.edge('p2.b','p3.t');d.edge('p3.b','p4.t');d.edge('p5.b','p6.t');
  d.zone(480,74,890,650,'Every chunk (audio thread)','rt');
  d.box('q1',504,108,250,84,'Song clock','the tick range of this chunk','plain',{n:1});
  d.box('q2',790,108,270,84,'Who is playing','timeline: the blocks under the play position. Launcher: clips, started on the bar.','plain',{n:2});
  d.box('q3',1096,108,250,84,'Which loop, which variation','loop number k; variation from the order list (1 1 1 2); loop start worked out from k, so no drift','plain',{n:3});
  d.box('q4',504,240,250,84,'Events in range','a cursor into the sorted list','plain',{n:4});
  d.box('q5',790,240,270,84,'Condition','every 2nd loop, first time only, fill held','plain',{n:5});
  d.box('q6',1096,240,250,84,'Chance','a random number worked out from (seed, event, k), so it can be repeated','plain',{n:6});
  d.box('q7',504,372,250,84,'Follow chords','the region at the tick where the note is heard; written step to heard step from the pitch map','plain',{n:7});
  d.box('q8',790,372,270,84,'Tuning','step to pitch. 12 notes to the octave by default; other tunings later.','plain',{n:8});
  d.box('q9',1096,372,250,84,'Event','sample offset in the chunk, note id, step, pitch, velocity','plain',{n:9,bold:1});
  d.box('q10',1096,520,250,70,'Module','gets its events with the chunk');
  d.box('q11',504,520,556,70,'Parameter columns and recorded controller moves','take the same path as far as step 6, then go to the parameter slots as sample-accurate values');
  d.edge('q1.r','q2.l');d.edge('q2.r','q3.l');
  d.edge('q3.b','q4.t',{mid:216});
  d.edge('q4.r','q5.l');d.edge('q5.r','q6.l');
  d.edge('q6.b','q7.t',{mid:348});
  d.edge('q7.r','q8.l');d.edge('q8.r','q9.l');d.edge('q9.b','q10.t',{kind:'note'});
  d.edge('p4.r','q4.l',{mid:466,kind:'data'});
  d.edge('p6.r','q7.l',{mid:474,kind:'data'});
  d.text(504,630,'Time is counted in ticks: 184 504 320 to the beat. That number divides exactly by every rows-per-beat from 1 to 16 and by the 256 steps of the delay column, so triplets, quintuplets and nudged notes are all exact.',{w:840,size:11.5});
  d.text(504,676,'Ticks become sample offsets only here, from the tempo at the start of the chunk. A live tempo change (tap, nudge, the first loop) needs nothing recompiled.',{w:840,size:11.5});
  return d;
};

D['07-parameters']=()=>{
  const d=diagram(1400,640,'Who moves a parameter','Every parameter of every module, and the volume, pan, mute and gate level of every link, is one slot in the engine.');
  [['s1','Pattern parameter columns','from the sequencer, sample-accurate'],['s2','Controllers','screen or MIDI learn. Cross-fader, viewport and switch blend several values. Soft takeover.'],['s3','Knob or slider in a module view','mouse drag or a typed value'],['s4','Scenes and snapshots','jump or fade to stored values']].forEach((b,i)=>d.box(b[0],40,90+i*84,330,70,b[1],b[2]));
  d.box('s5',40,426,330,84,'Modulators','LFO, envelope follower, random and the rest, each through a control link with its own base, range, multiplier and curve','ext');
  d.zone(450,74,440,460,'Parameter slot','rt');
  d.box('m1',480,110,380,84,'Base value','set by whoever wrote last: pattern, controller, hand or scene');
  d.box('m2',480,250,380,70,'+ Modulation','the sum of every control link that points here');
  d.box('m3',480,376,380,84,'Keep in range, then smooth','ramped across the chunk, so a jump in value never clicks','plain',{bold:1});
  d.edge('m1.b','m2.t');d.edge('m2.b','m3.t');
  d.edge('s1.r','m1.l:.2',{kind:'ctl',mid:400});d.edge('s2.r','m1.l:.4',{kind:'ctl',mid:415});d.edge('s3.r','m1.l:.6',{kind:'ctl',mid:430});d.edge('s4.r','m1.l:.8',{kind:'ctl',mid:440});
  d.edge('s5.r','m2.l',{kind:'ctl',mid:415});
  [['r4','Recording','moves by hand go to the events ring, then into a pattern on the lane of the controller view'],['r5','Hardware','values sent back: lights, motor faders, LED rings'],['r1','Module','receives the ramp with each chunk'],['r2','Link stages','link volume, pan, mute and gate level are slots too'],['r3','Screen','the current value as an atomic: the moving ring round a knob']].forEach((b,i)=>d.box(b[0],990,90+i*90,370,76,b[1],b[2]));
  d.edge('m1.r:.25','r4.l',{kind:'dash',mid:925});d.edge('m1.r:.7','r5.l',{kind:'dash',mid:940});
  d.edge('m3.r:.2','r1.l',{kind:'ctl',mid:925});d.edge('m3.r:.5','r2.l',{kind:'ctl',mid:940});d.edge('m3.r:.8','r3.l',{kind:'ctl',mid:955});
  d.text(40,570,'A time-based parameter can be held in beats. The slot keeps the musical value and the engine turns it into seconds from the song clock (or the beat of a pattern) for each chunk.',{w:1320,size:11.5});
  d.text(40,606,'Modulators are ordinary modules in the graph. They run before the modules they move. A ring of modulators moving each other is allowed: one of the links is read one chunk late.',{w:1320,size:11.5});
  return d;
};

D['08-module-interface']=()=>{
  const d=diagram(1400,690,'One module interface for everything','Built-in modules, drop-in modules and plugins all meet the engine through the same door.');
  d.box('host',40,110,250,330,'Engine: one node','It calls, in this order:\n\ndescribe()\nactivate(rate, largest chunk)\nprocess(chunk), again and again\nsave or load state\ndeactivate()\n\nand asks for extensions by name.','rt',{fs:12});
  d.zone(340,74,500,400,'noot-module-api: fixed C ABI, interface version major.minor','ext');
  d.box('i1',364,110,216,100,'Descriptor','ports (audio, note, control), parameters with unit, range and curve, commands, help text');
  d.box('i2',600,110,216,100,'Process','buffers, events with sample offsets, parameter ramps, song clock, tuning');
  d.box('i3',364,226,216,100,'State','settings as bytes, with the version number of the module itself');
  d.box('i4',600,226,216,100,'Extensions','optional, asked for by name: sample slots, data for a custom view, pattern beat');
  d.box('i5',364,342,452,110,'Safe Rust layer on top','A module author writes one Rust trait. A macro builds the C ABI table. A panic is caught at the border: the module is turned off and marked, and the music carries on.');
  d.box('k1',890,90,470,84,'Built-in modules','noot-modules. The same interface, compiled into the program.');
  d.box('k2',890,190,470,100,'Drop-in modules','One file in the modules folder, loaded at start or on rescan. The interface version is checked first: a module that cannot work is turned off with a message.');
  d.box('k3',890,306,470,84,'Plugin adapters','CLAP, VST3 and LV2. Each plugin appears as a module, with its own window and a plain parameter list.');
  d.box('k4',890,406,470,68,'Bridge process (optional)','a risky plugin runs outside; its audio crosses in shared memory','plain',{dash:1});
  d.edge('host.r',[340,275,'l'],{label:'calls'});
  d.edge('k1.l',[840,132,'r']);d.edge('k2.l',[840,240,'r']);d.edge('k3.l',[840,348,'r']);
  d.edge('k3.b','k4.t');
  d.zone(40,500,1320,160,'Built by the program from the descriptor alone: a module holds no screen code','work');
  row(d,'g',['Small view','Full view','Help page','Tagging','Modulation targets','MIDI learn','Pattern columns','Presets','Undo'].map(t=>[null,t]),57,534,134,44,144,'plain',{center:1,fs:12});
  d.edge([590,474],[590,500],{label:'descriptor'});
  d.text(57,610,'A scanner process lists plugins and drop-in modules, reads each descriptor and writes a cache for the browser. A crash while scanning only blocks that one file.',{size:11.5});
  d.text(57,632,'New abilities are added as new extensions. A module that does not know an extension is left alone, so old modules keep working.',{size:11.5});
  return d;
};

D['09-project-file']=()=>{
  const d=diagram(1400,740,'Project file, history and format versions','The current project never depends on the history. If the history cannot be read, the project still opens.');
  d.zone(30,74,400,470,'Project file: one SQLite database','store');
  [['t1','meta','save format version, NootTracker version, version needed to read'],['t2','document','the current project as JSON text, one row per part'],['t3','history','undo steps, only ever added to: time, label, operations'],['t4','snapshots','name, time, a full document'],['t5','blobs','samples and recordings, stored once by content hash']].forEach((b,i)=>d.box(b[0],48,108+i*72,364,60,b[1],b[2]));
  d.box('t6',48,474,364,54,'Project folder (optional)','samples as separate files, with relative paths','off',{dash:1});
  d.zone(450,74,450,470,'Open','ui');
  d.box('o1',474,108,402,54,'Read meta','always the same shape, in every version');
  d.box('o2',474,186,402,64,'Format newer than this program?','yes: refuse, name the version needed, touch nothing','io');
  d.box('o3',474,274,402,54,'Load document and snapshots','the history is read apart from them');
  d.box('o4',474,352,402,64,'Upgrade in memory','format N to N+1 and so on to the current one, one small step each');
  d.box('o5',474,440,402,84,'Carry the undo steps','a step that cannot be upgraded ends the history there, and the user is told before saving. The file on disk is still untouched.');
  d.edge('o1.b','o2.t');d.edge('o2.b','o3.t',{label:'no'});d.edge('o3.b','o4.t');d.edge('o4.b','o5.t');
  d.edge('t1.r','o1.l:.556',{kind:'data'});
  d.zone(920,74,450,470,'Save (background thread)','work');
  d.box('v1',944,108,402,64,'Document root from the UI','a pointer to a document that cannot change: nothing is copied or locked');
  d.box('v2',944,196,402,64,'First save in a new format','the old file is kept beside it as a backup');
  d.box('v3',944,284,402,84,'One transaction','changed document parts, new history steps, new blobs. The time taken depends on what changed, not on how long the history is.','plain',{bold:1});
  d.box('v4',944,392,402,64,'Autosave','the same, to a side file every few minutes; found again after a crash');
  d.edge('v1.b','v2.t');d.edge('v2.b','v3.t');d.edge('v3.b','v4.t');
  d.zone(30,564,1340,150,'History care: always asked for, never automatic','work');
  d.box('h1',48,598,640,96,'Drop history before a snapshot','Delete the steps. Keep older snapshots unless unticked. Find the blobs that the current document, the kept snapshots and the remaining steps no longer use, and delete them. Compact the file. The sizes are shown first.');
  d.box('h2',712,598,640,96,'Save a copy without history','Write a new file with the document, the chosen snapshots and only the blobs they use. The project itself is left alone.');
  return d;
};

D['10-latency']=()=>{
  const d=diagram(1400,560,'Where the delay comes from','48 kHz. One block is 5.3 ms at 256 frames and 1.3 ms at 64 frames. Sound card converter times vary; 1 ms each way is used here.');
  const X0=360,S=64;let g=`<line x1="${X0}" y1="92" x2="${X0+15*S}" y2="92" stroke="${C.line}"/>`;
  for(let ms=0;ms<=15;ms++){const x=X0+ms*S;g+=`<line x1="${x}" y1="92" x2="${x}" y2="98" stroke="${C.line}"/><text x="${x}" y="86" font-size="10.5" fill="${C.dim}" text-anchor="middle">${ms}${ms===15?' ms':''}</text>`}
  d.raw(g);
  const STY={wait:['url(#hatch)',C.rt],block:['#f3b58a',C.rt],card:['#d6dade','#8c949d']};
  const bar=(y,label,segs,total)=>{let x=X0,s=`<text x="${X0-14}" y="${y+18}" font-size="12" fill="${C.ink}" text-anchor="end">${label}</text>`;
    for(const [ms,k,t] of segs){const w=ms*S;s+=`<rect x="${x}" y="${y}" width="${w}" height="28" fill="${STY[k][0]}" stroke="${STY[k][1]}" stroke-width="1.2"/>`;if(t)s+=`<text x="${x+w/2}" y="${y+18}" font-size="11" fill="${C.ink}" text-anchor="middle">${esc(t)}</text>`;x+=w}
    d.raw(s+`<text x="${x+10}" y="${y+18}" font-size="12" font-weight="600" fill="${C.ink}">${total}</text>`)};
  d.text(40,126,'Note key or MIDI note to sound',{weight:700,fill:C.ink,size:13});
  bar(138,'256 frames',[[5.33,'wait','wait for the next callback: 0 to 5.3 ms'],[5.33,'block','output block: 5.3 ms'],[1,'card','card']],'6.3 to 11.7 ms');
  bar(176,'64 frames',[[1.33,'wait'],[1.33,'block'],[1,'card']],'2.3 to 3.7 ms');
  d.text(40,244,'Sound card in to out (monitoring, looper)',{weight:700,fill:C.ink,size:13});
  bar(256,'256 frames',[[1,'card','card'],[5.33,'block','input block: 5.3 ms'],[5.33,'block','output block: 5.3 ms'],[1,'card','card']],'12.7 ms');
  bar(294,'64 frames',[[1,'card'],[1.33,'block'],[1.33,'block'],[1,'card']],'4.7 ms');
  d.text(40,362,'What the engine adds',{weight:700,fill:C.ink,size:13});
  d.text(40,382,'No extra blocks. Chunks are cut inside the block the sound card asked for, so nothing is queued. A line-up delay is added only when a module with look-ahead is in the path, and the amount is shown on the output module.',{w:1320});
  d.text(40,436,'Screen',{weight:700,fill:C.ink,size:13});
  d.text(40,456,'Meters and the play position are read once per screen frame (16.7 ms at 60 Hz). Note keys do not wait for a frame: the window event thread sends them to the engine at once. The screen is never in the sound path.',{w:1320});
  d.text(40,510,'In practice',{weight:700,fill:C.ink,size:13});
  d.text(40,530,'For playing live: 64 or 128 frames. For mixing a big project: 256 or 512. The looper takes the measured in + out delay off what it records, so loops land on the beat.',{w:1320});
  return d;
};

D['11-render']=()=>{
  const d=diagram(1400,560,'Offline render: song to file','The same engine code as live playing, run without a sound card.');
  d.box('r1',40,150,200,100,'Document snapshot','the project as it is when Render is pressed');
  d.box('r2',280,150,220,100,'Render plan','range, sample rate, bit depth, a seed for random choices, the list of stems');
  d.zone(540,74,400,330,'Passes','rt');
  [['Full mix','fresh modules, fixed chunks, faster than real time'],['Stem: Drums','same seed: same chance, random and glitch choices'],['Stem: Bass','passes run side by side on spare cores'],['Stem: ...','a plugin that needs it is given real-time speed']].forEach((b,i)=>d.box('ps'+i,564,108+i*70,352,58,b[0],b[1]));
  d.box('tmp',980,158,160,84,'Float files','one per pass, in a temporary folder','io');
  d.box('out',1180,158,180,84,'Files on disk','wav, flac or ogg','io');
  d.edge('r1.r','r2.l');d.edge('r2.r',[540,200,'l']);d.edge([940,200,'r'],'tmp.l',{kind:'audio'});
  d.zone(40,424,1320,110,'Finishing steps, always in this order','work');
  row(d,'f',[['Tails and fade-out','ring out up to the limit; the fade reaches silence at the limit'],['Trim silence','one cut point for every stem; a very short fade'],['Normalise','optional'],['Dither','optional, always last'],['Encode','wav, flac, ogg']],56,456,240,64,262,'plain',{chain:'audio'});
  d.edge('tmp.b','f0.t',{via:[[1060,414],[176,414]],kind:'audio',label:'float audio',lp:[1000,410]});
  d.edge('f4.t:.609','out.b:.39',{kind:'audio'});
  return d;
};

D['12-stages']=()=>{
  const d=diagram(1400,514,'Order of work','Stages 1 to 6 are the ones in the requirements. Stage 0 is the groundwork that makes the "right from Stage 1" items true.');
  const S=[['Stage 0','Groundwork','- workspace, CI, rules for real-time code\n- audio out spike\n- UI toolkit spike\n- ticks, steps, ids\n- module interface v0\n- rings, collector, allocation trap\n- save file with a format version','a sine through the module interface, with no allocation in the callback'],
   ['Stage 1','Make a sound','- document, transactions, undo\n- engine: plan, chunks, swap\n- pattern playback\n- sample player, simple synth\n- module editor, tracker\n- save and load','a looping pattern you can edit while it plays, saved and reopened'],
   ['Stage 2','Make a song','- timeline, blocks, sections\n- effects, link stages, line-up delay\n- mixer view, visualisers\n- sample editor, browser\n- render\n- history and snapshots in the file\n- help, keys, full screen','a whole song, rendered to a file'],
   ['Stage 3','Make it move','- control links, parameter slots\n- modulators\n- controller editor\n- control map in the engine\n- recording moves\n- MIDI in, MIDI learn','a control desk that records its moves'],
   ['Stage 4','Make it musical','- scales, keys, chords\n- chord track, key changes\n- shift, then smart transpose\n- variations\n- groups\n- beat slicer, long files\n- polymeter, fit ratio','chords that the patterns follow'],
   ['Stage 5','Make it live','- duplex audio, sound card input\n- recording pages, file sink\n- looper, routing matrix\n- launcher, scenes\n- MIDI loop record, capture\n- live effects\n- stage safety','a loop station you can take on stage'],
   ['Stage 6','Open it up','- plugin scanner\n- CLAP, LV2, VST3\n- drop-in modules\n- SF2, granular\n- JACK, MIDI clock, Link\n- freeze, stems\n- several cores','plugins and user-made modules']];
  S.forEach((s,i)=>{const x=32+i*192;d.box('s'+i,x,84,184,200,s[0]+' - '+s[1],s[2],i?'plain':'work',{fs:11});
    d.box('u'+i,x,314,184,66,null,s[3],'store',{fs:11});if(i)d.edge('s'+(i-1)+'.r:.08','s'+i+'.l:.08')});
  d.text(32,306,'Usable at the end of the stage:',{size:11,fill:C.ink,weight:600});
  d.zone(32,400,1336,92,'Right from Stage 1, because they are hard to change later','rt');
  row(d,'k',['Song clock in ticks, any rows per beat','Notes are tuning steps, not the 12 note names','Built-in modules use the module interface','Save files carry a format version'].map(t=>[null,t]),50,430,316,46,328,'plain',{center:1,fs:12});
  return d;
};

for(const [name,f] of Object.entries(D)){fs.writeFileSync(path.join(__dirname,name+'.svg'),f().svg());console.log(name+'.svg')}
