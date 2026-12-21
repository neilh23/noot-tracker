// misc family builders: welcome, settings, mixer, sample editor, looper full view. Loaded after ui.js.

const crumbs=(a)=>`<span class="crumbs">${a.map((t,i)=>`${i?icon('chevR',11):''}<span class="${i===a.length-1?'on':''}">${t}</span>`).join('')}</span>`;
const bul=(t,c)=>`<div class="bul" ${c?`style="--c:${c}"`:''}><span>${t}</span></div>`;
const srow=(lb,ctl,sub,cls)=>`<div class="srow ${cls||''}"><span class="lb">${lb}${sub?`<small>${sub}</small>`:''}</span>${ctl}</div>`;
const scard=(span,title,ic,body,chipHtml)=>`<div class="scard" style="grid-column:span ${span}"><h3>${icon(ic,14)}${title}${chipHtml||''}</h3>${body}</div>`;
const opt=(on,title,sub,extra,dis)=>`<div class="opt ${on?'on':''} ${dis?'dis':''}"><span class="rb ${on?'on':''}" style="margin-top:1px"></span><span class="grow"><b>${title}${extra||''}</b><small>${sub}</small></span></div>`;

// small wiring diagram: nodes [{x,y,w,h,c,t,sub,dash}], links [[from,to,'dash'?]]
function diagram(o){
  const N=o.nodes,fs=o.fs||11;let s='';
  (o.links||[]).forEach(l=>{const a=N[l[0]],b=N[l[1]];const x1=a.x+a.w,y1=a.y+a.h/2,x2=b.x,y2=b.y+b.h/2,dx=Math.max(8,(x2-x1)*.5);
    s+=`<path d="M${x1} ${y1}C${x1+dx} ${y1},${x2-dx} ${y2},${x2} ${y2}" fill="none" stroke="var(--audio)" stroke-width="${o.lw||1.6}" stroke-linecap="round" ${l[2]?'stroke-dasharray="4 3" opacity=".7"':''}/>`});
  N.forEach(n=>{
    s+=`<rect x="${n.x}" y="${n.y}" width="${n.w}" height="${n.h}" rx="${o.r||4}" style="fill:color-mix(in srgb,${n.c} ${n.t?20:62}%,var(--m0));stroke:color-mix(in srgb,${n.c} 80%,#000)" stroke-width="1" ${n.dash?'stroke-dasharray="4 3"':''}/>`;
    if(n.t){if(!n.dash)s+=`<path d="M${n.x+3} ${n.y+1.500}h${n.w-6}" stroke="${n.c}" stroke-width="3" stroke-linecap="round"/>`;
      s+=`<text x="${n.x+n.w/2}" y="${n.y+n.h/2+(n.sub?-1:4.500)}" text-anchor="middle" font-size="${fs}" font-weight="500" fill="var(--ink)">${n.t}</text>`;
      if(n.sub)s+=`<text x="${n.x+n.w/2}" y="${n.y+n.h/2+12.500}" text-anchor="middle" font-size="${fs-1.500}" fill="var(--ink3)">${n.sub}</text>`}});
  return `<svg width="${o.fluid?'100%':o.w}" height="${o.h}" viewBox="0 0 ${o.w} ${o.h}" style="display:block;font-family:Montserrat">${s}</svg>`;
}

// ---------- welcome / new project ----------
const TPLS=[
 {id:'empty',name:'Empty',desc:'Just a sound card output. Wire everything up yourself.',
  dg:{nodes:[{x:76,y:28,w:48,h:26,c:C.grey}],links:[]}},
 {id:'starter',name:'Starter kit',desc:'Drums, bass and a synth, already wired to the output.',
  dg:{nodes:[{x:12,y:8,w:46,h:18,c:C.orange},{x:12,y:32,w:46,h:18,c:C.blue},{x:12,y:56,w:46,h:18,c:C.violet},{x:146,y:28,w:42,h:26,c:C.grey}],links:[[0,3],[1,3],[2,3]]}},
 {id:'loop',name:'Loop station',desc:'Live looping from the sound card into effect chains.',
  dg:{nodes:[{x:4,y:32,w:28,h:18,c:C.red},{x:42,y:32,w:30,h:18,c:C.orange},{x:82,y:32,w:30,h:18,c:C.yellow},{x:124,y:6,w:30,h:14,c:C.teal},{x:124,y:25,w:30,h:14,c:C.blue},{x:124,y:44,w:30,h:14,c:C.pink},{x:124,y:63,w:30,h:14,c:C.grey,dash:1},{x:168,y:29,w:28,h:24,c:C.grey}],links:[[0,1],[1,2],[2,3],[2,4],[2,5],[2,6,1],[3,7],[4,7],[5,7],[6,7,1]]}},
 {id:'tracker',name:'Tracker classic',desc:'8 sample player tracks, like an old-school tracker.',
  dg:{nodes:[0,1,2,3,4,5,6,7].map(i=>({x:10+(i>>2)*48,y:5+(i&3)*19,w:36,h:13,c:[C.orange,C.yellow,C.green,C.teal,C.blue,C.violet,C.pink,C.brown][i]})).concat([{x:146,y:28,w:42,h:26,c:C.grey}]),links:[0,1,2,3,4,5,6,7].map(i=>[i,8])}},
];
const TDET={
 starter:{name:'Starter kit',chips:['4 modules','3 links','3 empty patterns'],
  dg:{w:840,h:222,fs:12,nodes:[{x:40,y:14,w:176,h:50,c:C.orange,t:'Drums',sub:'Drum synth'},{x:40,y:86,w:176,h:50,c:C.blue,t:'Bass',sub:'Simple synth'},{x:40,y:158,w:176,h:50,c:C.violet,t:'Synth',sub:'Simple synth'},{x:630,y:78,w:176,h:66,c:C.grey,t:'Main out',sub:'Sound card output'}],links:[[0,3],[1,3],[2,3]]},
  items:[['A drum synth, a bass and a lead synth, wired to the sound card output',C.orange],['One empty 4-bar pattern per module, so you can start typing notes',C.blue],['A "Mix" controller view with a slider per module',C.violet],['No plugins needed: everything is a built-in module',C.grey]],
  defs:[['Tempo','124.00','BPM'],['Time signature','4 / 4',''],['Rows per beat','4',''],['Pattern length','4','bars'],['Key','A minor','']]},
 loop:{name:'Loop station',chips:['10 modules','3 effect chain groups','Controller view included'],
  dg:{w:840,h:222,fs:12,nodes:[{x:10,y:80,w:144,h:60,c:C.red,t:'Sound card input',sub:'Guitar, mic...'},{x:186,y:80,w:108,h:60,c:C.orange,t:'Looper',sub:'8 slots'},{x:326,y:80,w:140,h:60,c:C.yellow,t:'Routing matrix',sub:'8 loops x 4 sends'},{x:506,y:8,w:148,h:42,c:C.teal,t:'Dub echo',sub:'Effect chain (group)'},{x:506,y:62,w:148,h:42,c:C.blue,t:'Filter sweep',sub:'Effect chain (group)'},{x:506,y:116,w:148,h:42,c:C.pink,t:'Crushed',sub:'Effect chain (group)'},{x:506,y:172,w:148,h:38,c:C.grey,t:'(dry)',dash:1},{x:690,y:78,w:144,h:64,c:C.grey,t:'Sound card output',sub:'Main out'}],links:[[0,1],[1,2],[2,3],[2,4],[2,5],[2,6,1],[3,7],[4,7],[5,7],[6,7,1]]},
  items:[['A looper with 8 slots, each slot with its own output',C.orange],['A routing matrix: send any loop to any effect chain on the fly',C.yellow],['Three effect chains as groups (Dub echo, Filter sweep, Crushed) and a dry path',C.teal],['Matching controller editor view included: looper buttons, matrix grid, chain controls, tempo',C.violet],['Keys and Bass synth for MIDI looping, a Cue out for headphones and a file sink to record the set',C.blue]],
  defs:[['Tempo','Set by first loop',''],['Time signature','4 / 4',''],['Rows per beat','4',''],['Pattern length','4','bars'],['Looper length','First recording','']]},
};
function welcome(o){
  const d=TDET[o.sel];
  const rec=o.recents.map((r,i)=>`<div class="rcnt ${i===0&&o.hiFirst?'on':''}" style="--c:${r[3]}"><span class="ric">${icon(r[4]||'note',16)}</span><span style="min-width:0"><b>${r[0]}</b><small>${r[1]}</small></span><span class="when">${r[2]}</span></div>`).join('');
  const ex=[['Night Drive','Arps and pads that follow the chords','',C.violet,'note'],['Seven Over Four','A 7/8 riff drifting over 4/4 drums','',C.green,'loop'],['Loop Station Demo','Guitar loops sent into three effect chains','',C.orange,'mic'],['Slice and Dice','A drum break chopped in the beat slicer','',C.brown,'scissors'],['Bank Holiday','Eight sample tracks, tracker style','',C.teal,'grid']];
  const steps=['Wire two modules together and hear a sound','Write a pattern from the computer keyboard','Arrange patterns and chords into a song','Tag a knob and move it in the controller editor','Find any action with'];
  return `<div class="scrim" style="z-index:20"></div><div class="wl">
   <div class="wl-head metal"><span class="mark">${icon('wave',24)}</span><div><h1>noot</h1><span class="dim">Version 0.6 - Linux</span></div><span class="grow"></span>
     <span class="row dim">${cb(true)}Show this screen at start</span><span class="sep" style="margin:22px 4px"></span><span class="btn">${icon('file',13)}Import MIDI file...</span><span class="btn">${icon('folder',13)}Open project... ${kbd('Ctrl+O')}</span></div>
   <div class="wl-body">
    <div class="wl-col"><h3>Recent projects</h3><div class="col" style="gap:2px">${rec}</div><span class="grow"></span>
      <div class="card" style="padding:10px 12px"><div class="row" style="gap:7px"><span class="led on"></span><b>Plugin and module scan finished</b></div>
        <div class="note" style="margin-top:5px">38 plugins found (12 VST3, 9 CLAP, 17 LV2) and 4 native modules in ~/NootTracker/modules.</div>
        <div class="row" style="margin-top:7px;gap:6px">${chip(icon('warn',10)+'1 turned off','','warn')}<span class="note">GlitchBox 0.3 was built for an older module interface.</span></div></div></div>
    <div class="wl-col"><h3>New project <span class="dim">Start from a template, or from nothing</span></h3>
      <div class="tpls">${TPLS.map(t=>`<div class="tpl ${t.id===o.sel?'on':''}">${t.id===o.sel?`<span class="tick">${icon('check',12)}</span>`:''}<div class="thumb">${diagram(Object.assign({w:200,h:80,lw:1.300,r:3,fluid:1},t.dg))}</div><b>${t.name}</b><p>${t.desc}</p></div>`).join('')}</div>
      <div class="card tdet"><div class="row"><b style="font-size:14px">${d.name}</b>${d.chips.map(c=>chip(c)).join('')}<span class="grow"></span><span class="dim">You can change all of this after the project is made</span></div>
        <div class="dgm" style="height:234px">${diagram(d.dg)}</div>
        <div class="row" style="align-items:flex-start;gap:28px;flex:1;min-height:0">
          <div class="col grow" style="gap:6px"><span class="cap">What is in it</span>${d.items.map(i=>bul(i[0],i[1])).join('')}</div>
          <div class="col" style="width:300px;gap:7px;flex:none"><span class="cap">Defaults for this project</span><div class="defs">${d.defs.map(f=>`<span>${f[0]}</span>${field(f[1],{w:150,unit:f[2],mono:1})}`).join('')}</div></div>
        </div></div>
      <div class="row" style="gap:8px"><span class="cap">Name</span>${field(o.name+'<span style="border-left:1.500px solid var(--ink);height:14px;margin-left:1px"></span>',{w:150,focus:1,style:'height:30px;font-weight:500'})}
        <span class="cap" style="margin-left:6px">Samples</span>${seg(['In the project file','In a project folder'],1)}
        <span class="dim mono" style="font-size:10px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;min-width:0">~/NootTracker/${o.name}/</span><span class="grow"></span><span class="btn lg acc">Create project ${kbd('Enter')}</span></div></div>
    <div class="wl-col"><h3>Example projects</h3><div class="col" style="gap:2px">${ex.map(r=>`<div class="rcnt" style="--c:${r[3]}"><span class="ric">${icon(r[4],16)}</span><span style="min-width:0"><b>${r[0]}</b><small>${r[1]}</small></span><span class="when btn sm">Open</span></div>`).join('')}</div>
      <span class="grow"></span>
      <div class="tour"><div class="row"><span class="num on" style="width:26px;height:26px">${icon('help',14)}</span><div><b style="font-size:13px">New here? Take the 2 minute tour</b><div class="note" style="color:var(--ink2)">It runs on the starter kit while the music plays.</div></div></div>
        ${steps.map((s,i)=>`<div class="st"><span class="num">${i+1}</span><span>${s}${i===4?' '+kbd('Ctrl+K'):''}</span></div>`).join('')}
        <div class="row" style="margin-top:2px"><span class="btn blue">Start the tour</span><span class="btn ghost">Not now</span><span class="grow"></span><span class="note" style="color:var(--ink2)">5 steps</span></div></div>
      <div class="card" style="padding:10px 12px;display:flex;flex-direction:column;gap:6px"><b>Help is never far away</b>
        <div class="row" style="gap:8px">${kbd('F10')}<span class="note" style="color:var(--ink2)">The help strip lists the keys that work now</span></div>
        <div class="row" style="gap:8px">${kbd('Ctrl+K')}<span class="note" style="color:var(--ink2)">Command search: every action and its key</span></div></div></div>
   </div></div>`;
}
function welcomeScreen(o){
  app({ws:'modules',project:'No project open',dirty:false,title:o.title,
   t:{pos:'1.1.1',time:'0:00.0',bpm:'120.00',key:'-',chord:'-',cpu:1,head:.04,mL:0,mR:0},
   body:`<div class="wbar"><span class="ttl">Module editor</span>${seg(['Graph','Mixer'],0)}<span class="grow"></span><span class="dim">No modules yet</span></div><div class="wbody"><div class="graph"></div></div>${welcome(o)}`,
   help:{ctx:'Start',keys:[['Up / Down','pick a template'],['Enter','create project'],['Ctrl+O','open a project'],['Ctrl+K','search every command'],['F1 - F5','switch workspace'],['Esc','close this screen']],tip:o.tip},
   status:Object.assign({msg:'No project open',saved:'Nothing to save yet',midiOn:false},o.status||{})});
}

// ---------- settings ----------
const SPAGES=[['Audio','out','Device, sample rate, buffer'],['MIDI','midi','Devices in and out'],['Plugins and modules','box','Folders, rescan, blocked list'],['Keys','keys','Change any key binding'],['Look','palette','Theme, colours, size'],['Defaults','sliders','New patterns and projects'],['Files','folder','Samples, projects, autosave'],['Help','help','Context help and tooltips'],['Live','target','Launching, looper, capture']];
function settingsScreen(o){
  const p=SPAGES.find(x=>x[0]===o.page);
  app(Object.assign({ws:'settings',title:o.title,
   body:`<div class="wbar"><span class="ttl">Settings</span>${field('<span class="dim">Search settings</span>',{icon:'search',w:240})}<span class="grow"></span><span class="dim">Settings are kept on this computer, not in the project</span><span class="sep"></span><span class="btn sm">Reset this page</span><span class="btn sm">${icon('save',12)}Export settings...</span></div>
   <div class="wbody"><div class="set"><div class="snav">${SPAGES.map(s=>`<div class="ni ${s[0]===o.page?'on':''}">${icon(s[1],16)}<span><b>${s[0]}</b><small>${s[2]}</small></span></div>`).join('')}<span class="grow"></span><div class="note" style="padding:8px 10px">Every action can have a key, and every key can be changed under Keys.</div></div>
   <div class="spage"><h2>${o.page}<span>${o.sub}</span></h2><div class="sgrid" style="grid-template-rows:${o.rows}">${o.cards}</div></div></div></div>`},o.app));
}
const latBox=(l,v,u)=>`<div class="lat"><span class="cap">${l}</span><span><span class="big">${v}</span> <span class="dim">${u}</span></span></div>`;
function pageAudio(){
  const tbl=[[1,'Out 1+2','Main','Stereo out',.7,`${chip('Main out',C.grey)}<span class="dim">sink in use</span>`],[1,'Out 3+4','Cue / headphones','Stereo out',0,`<span class="btn sm">${icon('plus',11)}Add output sink</span>`],[1,'In 1','Guitar','Mono in',.34,`<span class="btn sm">${icon('plus',11)}Add input source</span>`],[1,'In 2','Mic','Mono in',.07,`<span class="btn sm">${icon('plus',11)}Add input source</span>`],[0,'In 3+4','Line pair','Stereo in',0,'<span class="dim">off</span>']];
  return scard(4,'Audio system','cpu',
     opt(1,'ALSA','The normal Linux audio system. noot talks to the sound card directly.')+
     opt(0,'JACK','Low-latency audio, and connects noot to other music programs.',chip('Later'),1)+
     opt(0,'PipeWire','Common on modern Linux. Runs JACK programs and can keep two sound cards in step.',chip('Later'),1)+
     `<span class="grow"></span><div class="row" style="gap:7px"><span class="led on"></span><span>Running</span><span class="dim">Scarlett 4i4 USB at 48 000 Hz, 24 bit</span></div>`)
  +scard(4,'Devices','out',
     srow('Output device',field('Scarlett 4i4 USB (hw:2,0)',{dd:1,w:280}))+
     srow('Input device',field('Scarlett 4i4 USB (hw:2,0)',{dd:1,w:280}))+
     srow('Second output device','<span class="row">'+field('None - use Out 3+4 for cue',{dd:1,w:280})+'</span>','For a separate headphone mix')+
     `<div class="note">Using two sound cards at once is hard, because their clocks drift apart. A sound card with several outputs is the simple answer.</div>
     <span class="grow"></span><div class="row"><span class="btn sm">${icon('loop',12)}Rescan devices</span><span class="dim">2 devices found</span></div>`)
  +scard(4,'Sample rate and buffer','clock',
     srow('Sample rate',`<span class="row">${seg(['44.1','48','88.2','96'],1)}<span class="dim">kHz</span></span>`)+
     srow('Buffer size',`<span class="row">${seg(['64','128','256','512','1024','2048'],2)}<span class="dim">samples</span></span>`)+
     `<div class="row" style="gap:8px;margin-top:2px">${latBox('Output delay','5.3','ms')}${latBox('Input delay','5.3','ms')}${latBox('Round trip','10.7','ms')}</div>
     <div class="row" style="gap:10px"><span class="dim" style="white-space:nowrap">Dropout risk at this size</span>${hbar(.2,'','flex:1')}<b>Low</b></div>
     <span class="grow"></span><div class="note">A smaller buffer means less delay but more CPU work. Loops and recordings are lined up for this delay automatically.</div>`)
  +scard(8,'Inputs and outputs','split',
     `<div class="stbl" style="grid-template-columns:34px 86px minmax(0,1fr) 96px 190px 230px"><span class="h">On</span><span class="h">Channels</span><span class="h">Name</span><span class="h">Kind</span><span class="h">Level now</span><span class="h">In the module editor</span>
     ${tbl.map(r=>`<span>${cb(r[0])}</span><span class="mono" style="${r[0]?'':'color:var(--ink4)'}">${r[1]}</span><span>${field(r[2],{style:'width:100%;max-width:330px;'+(r[0]?'':'opacity:.6')})}</span><span class="dim">${r[3]}</span><span>${hbar(r[4],'','width:170px')}</span><span style="gap:8px">${r[5]}</span>`).join('')}</div>
     <span class="grow"></span><div class="row" style="gap:10px"><span class="note grow">Each sound card has an output sink and an input source that can be added in the module editor. A card with several outputs can carry a separate headphone mix. Audio is mono or stereo only for now.</span><span class="btn sm">Pair or split channels...</span></div>`)
  +scard(4,'Performance','cpu',
     srow('CPU cores used for sound',`<span class="row">${hfader(.72,140)}<b class="mono" style="white-space:nowrap">6 of 8</b></span>`,'Modules that do not depend on each other run at the same time')+
     srow('CPU use now',`<span class="row">${hbar(.14,'','width:140px')}<b class="mono" style="width:60px;text-align:right">14 %</b></span>`)+srow('How close to dropping out',`<span class="row">${hbar(.2,'','width:140px')}<b style="width:60px;text-align:right">Far off</b></span>`)+
     srow('Dropouts this session',`<span class="row"><span class="big">0</span><span class="btn sm">Reset</span></span>`)+
     srow('Warn in the status area when audio drops out',sw(true),'Never a pop-up box while the music plays')+
     srow('Load samples in the background',sw(true),'Slow work is swapped in when ready, with no gap or click'))
  +scard(4,'Monitoring and recording','phones',
     srow('Hear the input through its effects while recording',sw(true))+
     srow('I monitor through the sound card',sw(false),'Turns this off, to avoid hearing it twice or late')+
     srow('Count-in before recording',seg(['Off','1 bar','2 bars'],1))+
     srow('Metronome plays on',field('Out 1+2 - Main',{dd:1,w:200})))
  +scard(4,'Master tuning','sine',
     srow('A =',`<span class="row"><span class="btn sm sq">${icon('minus',11)}</span>${field('440.0',{unit:'Hz',w:96,mono:1})}<span class="btn sm sq">${icon('plus',11)}</span></span>`,'For playing along with real instruments')+
     srow('Quick set',`<span class="row" style="gap:4px">${chip('432')}${chip('440','','blue')}${chip('442')}${chip('444')}</span>`)+
     srow('Tuning for new projects',field('12 notes per octave (standard)',{dd:1,w:240}))+
     `<span class="grow"></span><div class="note">Other tunings load from Scala files (.scl and .kbm). The chord track needs the standard 12-note tuning.</div>`)
  +scard(4,'Test and status','wave',
     srow('Test tone',`<span class="row">${field('Out 1+2 - Main',{dd:1,w:150})}<span class="btn sm">${icon('play',10)}Play test tone</span></span>`,'A quiet 440 Hz sine, left then right')+
     srow('Measured round trip',`<span class="row"><b class="mono">10.7 ms</b><span class="btn sm">Measure with a cable...</span></span>`)+
     srow('Sound card clock','<span class="row"><span class="led on"></span>Steady at 48 000 Hz</span>')+
     srow('Period','<span class="mono dim">256 samples x 2 periods</span>'));
}
function pageLive(){
  const press=[['<i></i>','Press','Record'],['<i></i><i></i>','Press again','Play'],['<i></i><i></i><i></i>','Press again','Overdub'],['<i></i><i class="o"></i><i></i>','Double-press','Stop'],['<i class="h"></i>','Hold','Clear the slot']];
  const hw=[['Launchpad Mini - Loop station','Launchpad Mini MK3','64 pads, 16 buttons, lights sent back','4 projects',1],['FCB1010 pedal board','Behringer FCB1010','10 foot switches, 2 pedals','3 projects',1],['nanoKONTROL2 - Mix','Korg nanoKONTROL2','8 faders, 8 knobs, 24 buttons','6 projects',0],['Keystation 49 - bass / pads split','M-Audio Keystation 49','49 keys, 2 wheels, split at C3','2 projects',0]];
  return scard(4,'Launching','play',
     srow('Launch timing',seg(['Next bar','Next beat','End of pattern'],0),'When a pressed slot or scene starts')+
     srow('Stop timing',seg(['Next bar','Next beat','At once'],0))+
     srow('Launching a scene stops other lanes',sw(false))+
     srow('Follow action for new slots',field('None',{dd:1,w:170}),'Play next, play a random one, or stop')+
     srow('Record the performance into the timeline',sw(true),'Everything launched and every controller moved'))
  +scard(4,'Looper','loop',
     srow('Default loop length',seg(['First recording','1','2','4','8 bars'],0))+
     srow('If the song is empty, the first loop sets the tempo',sw(true),'Guessed between 70 and 140 BPM')+
     srow('Recording starts and stops',seg(['On the bar','On the beat','At once'],0),'Even if the button is pressed a little early or late')+
     srow('Allow for input delay automatically',`<span class="row"><span class="dim mono">5.3 ms</span>${sw(true)}</span>`)+
     srow('Keep every take in the project',`<span class="row"><span class="dim">up to</span>${field('8',{w:44,mono:1})}<span class="dim">per slot</span>${sw(true)}</span>`))
  +scard(4,'One-button pedal','pedal',
     `<div class="stbl" style="grid-template-columns:70px minmax(0,1fr) 200px"><span class="h">Presses</span><span class="h">On the pedal</span><span class="h">What the slot does</span>
     ${press.map(r=>`<span><span class="press">${r[0]}</span></span><span>${r[1]}</span><span>${field(r[2],{dd:1,style:'width:100%'})}</span>`).join('')}</div>
     <span class="grow"></span>`+srow('Double-press within',`<span class="row">${field('300',{unit:'ms',w:84,mono:1})}<span class="dim">hold for</span>${field('0.8',{unit:'s',w:74,mono:1})}</span>`))
  +scard(4,'MIDI capture and loop record','target',
     srow('Always remember what was played',sw(true),'Even when not recording, so nothing is lost')+
     srow('Remember the last',`<span class="row">${seg(['4','8','16','32'],1)}<span class="dim">bars</span></span>`)+
     srow('Timing of captured notes',seg(['Keep the feel','Snap to rows'],0),'Small differences go in the delay column')+
     srow('A captured pattern goes to',seg(['Pattern list','Launcher slot'],1),'Starts looping at the next bar')+
     srow('Loop record default',seg(['Replace','Overdub','New take'],1)))
  +scard(4,'Controllers and safety','lock',
     srow('Soft takeover',sw(true),'A value only moves once the hardware knob catches up with it')+
     srow('Send values back to hardware',sw(true),'Lights on buttons, motor faders, LED rings')+
     srow('Lock mode stops',`<span class="row" style="gap:7px;white-space:nowrap">${cb(1)}modules<span></span>${cb(1)}links<span></span>${cb(1)}patterns</span>`,'Controllers, launch buttons and loopers still work')+
     srow('Turn lock mode on in performance mode',sw(true))+
     srow('Tempo nudge',`<span class="row">${field('2.0',{unit:'%',w:74,mono:1})}<span class="dim">while held</span></span>`))
  +scard(4,'Cue and getting ready','phones',
     srow('Cue (pre-listen) output',field('Out 3+4 - Cue / headphones',{dd:1,w:230}),'Hear a pattern or loop before the audience does')+
     srow('Cue level',`<span class="row">${hfader(.6,150)}<b class="mono" style="width:56px;text-align:right">-8.0 dB</b></span>`)+
     srow('Mix the main output into the cue',`<span class="row">${hfader(.3,150,C.grey)}<b class="mono" style="width:56px;text-align:right">30 %</b></span>`)+
     srow('Load everything for the set into memory',sw(true),'Nothing loads from disk in a way that could cause a gap')+
     `<div class="row" style="gap:7px"><span style="color:var(--ok)">${icon('check',14)}</span><span>Friday set is ready:</span><span class="dim">46 samples, 212 MB in memory, no missing files</span></div>`)
  +scard(8,'Saved hardware controller setups','sliders',
     `<div class="stbl" style="grid-template-columns:minmax(0,1.300fr) minmax(0,1fr) minmax(0,1.300fr) 84px 150px"><span class="h">Setup</span><span class="h">Device</span><span class="h">Mapped</span><span class="h">Used in</span><span class="h">This project</span>
     ${hw.map(r=>`<span style="gap:8px">${icon('midi',14)}<b>${r[0]}</b></span><span class="dim">${r[1]}</span><span class="dim">${r[2]}</span><span class="dim">${r[3]}</span><span>${r[4]?`<span class="row" style="gap:6px"><span class="led on"></span>In use</span>`:`<span class="btn sm">Use in this project</span>`}</span>`).join('')}</div>
     <span class="grow"></span><div class="row"><span class="note grow">Setups are saved here, not in a project, so a MIDI controller does not need to be learned again every time.</span><span class="btn sm">${icon('save',12)}Save current mappings as a setup...</span><span class="btn sm">Import...</span></div>`)
  +scard(4,'Keyboard target','piano',
     srow('The MIDI keyboard plays',seg(['The selected module','A fixed module'],0))+
     srow('Change the selection with',field('FCB1010 switches 9 and 10',{dd:1,w:210}),'A controller or a pedal, so hands stay on the keys')+
     srow('Remember splits and layers',seg(['In the project','In the setup'],0),'One keyboard can play several modules at once')+`<span class="grow"></span>${kbdSplit(506)}`);
}

// ---------- mixer ----------
const DBS=[['+6',1],['0',.8],['-6',.68],['-12',.56],['-24',.38],['-48',.16],['-inf',0]];
function strip(s){
  const cls=(s.child?'child ':'')+(s.sel?'sel ':'')+(s.mute?'muted':'');
  return `<div class="strip ${cls}" style="--c:${s.c};${s.w?`width:${s.w}px`:''}">
    <div class="sh"><b>${icon(s.icon||'wave',12)}<span style="overflow:hidden;text-overflow:ellipsis">${s.name}</span>${s.grp?`<span style="margin-left:auto">${icon('chevL',11)}</span>`:''}</b><small>${s.type}</small></div>
    <div class="kn">${(s.knobs||[]).map(k=>knob(Object.assign({size:26,color:s.c},k))).join('')}</div>
    <div class="hr"></div>
    <div class="to"><span class="cap">Links to</span>${(s.to||[]).map(t=>`<span class="t ${t[4]||''}"><i style="--c:${t[2]||C.grey}"></i>${t[0]}${t[3]?`<b>${t[3]}</b>`:''}<span>${t[1]}</span></span>`).join('')}</div>
    <div class="hr"></div>
    ${knob({v:s.pan==null?.5:s.pan,size:34,bi:1,color:'var(--ink3)',label:'Pan',text:s.pt||'C'})}
    <div class="fz"><span class="scale">${DBS.map(d=>`<span style="bottom:${d[1]*100}%">${d[0]}</span>`).join('')}</span>
      <span class="fader" style="--v:${s.v};--c:${s.c}"><span class="slot"></span><span class="fill"></span><span class="fc"></span></span>
      <span class="vu2"><span class="vu"><i style="--v:${s.mute?0:s.l}"></i></span><span class="vu"><i style="--v:${s.mute?0:s.r}"></i></span></span></div>
    <span class="dbf ${s.clip?'clip':''}">${s.db}</span>
    <span class="msb3"><i class="m ${s.mute?'on':''}">M</i><i class="s ${s.solo?'on':''}">S</i><i class="b ${s.byp?'on':''}">B</i></span>
    <div class="cpu"><span>CPU</span>${hbar((parseFloat(s.cpu)||0)/8,'plain','flex:1;height:4px')}<span class="mono">${s.cpu}%</span></div></div>`;
}
function spectrum(w,h,seed){
  const r=rng(seed),n=Math.floor(w/5.400);let s='';
  for(let i=0;i<n;i++){const t=i/n;let v=.8-t*.4+Math.exp(-Math.pow((t-.12)/.07,2))*.16+Math.exp(-Math.pow((t-.52)/.1,2))*.1-(t>.86?(t-.86)*3:0);v=Math.max(.04,Math.min(.97,v*(.86+.24*r())));
    s+=`<rect x="${(i*5.400+1).toFixed(1)}" y="${(h-v*h).toFixed(1)}" width="3.800" height="${(v*h).toFixed(1)}" rx="1" fill="${v>.9?'#e04a3a':'var(--lcd-ink)'}" opacity="${(.55+v*.45).toFixed(2)}"/>`}
  for(let k=1;k<4;k++)s+=`<path d="M0 ${h*k/4}H${w}" stroke="rgba(255,255,255,.1)"/>`;
  return `<svg class="scr" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${s}</svg>`;
}
function gonio(sz,seed){
  const r=rng(seed),c=sz/2,R=sz/2-8;let s=`<path d="M${c} 6L${sz-6} ${c}L${c} ${sz-6}L6 ${c}Z" fill="none" stroke="rgba(255,255,255,.16)"/><path d="M${c-R*.71} ${c-R*.71}L${c+R*.71} ${c+R*.71}M${c+R*.71} ${c-R*.71}L${c-R*.71} ${c+R*.71}M${c} 6V${sz-6}" stroke="rgba(255,255,255,.1)"/>`;
  const g=()=>(r()+r()+r()+r()-2)/2;
  for(let i=0;i<340;i++){const m=g()*.95,sd=g()*.34;s+=`<circle cx="${(c+sd*R).toFixed(1)}" cy="${(c-m*R).toFixed(1)}" r=".9" fill="var(--lcd-ink)" opacity=".7"/>`}
  s+=`<text x="12" y="16" font-size="9" font-weight="500" fill="rgba(255,255,255,.5)" font-family="Montserrat">L</text><text x="${sz-18}" y="16" font-size="9" font-weight="500" fill="rgba(255,255,255,.5)" font-family="Montserrat">R</text>`;
  return `<svg class="scr" width="${sz}" height="${sz}" viewBox="0 0 ${sz} ${sz}">${s}</svg>`;
}
function scope(w,h,seed){
  const r=rng(seed);let p=[];for(let i=0;i<=w;i+=2){const t=i/w;const y=h/2-(Math.sin(t*31)*.5+Math.sin(t*83+1)*.22+(r()-.5)*.2)*h*.42*(.55+.45*Math.sin(t*6.300+.6));p.push(`${i} ${y.toFixed(1)}`)}
  return `<svg class="scr" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><path d="M0 ${h/2}H${w}" stroke="rgba(255,255,255,.12)"/><path d="M${p.join('L')}" fill="none" stroke="var(--lcd-ink)" stroke-width="1.200"/></svg>`;
}
// loudness bar on a -36..0 LUFS scale with a target tick
const lufsBar=(l,v,t)=>`<div class="row" style="gap:8px"><span class="dim" style="width:66px;flex:none">${l}</span><span style="position:relative;flex:1">${hbar((v+36)/36)}<span style="position:absolute;top:-2px;bottom:-2px;left:${(t+36)/36*100}%;border-left:2px solid var(--ink)"></span></span><b class="mono" style="width:38px;text-align:right">${v.toFixed(1)}</b></div>`;

// ---------- module full view head ----------
function dockHead(m){
  return `<div class="dhead" style="--c:${m.c}"><span class="nm">${icon(m.icon||'wave',15)}${m.name}</span><span class="dim">${m.type}</span><span class="sep" style="margin:10px 2px"></span><span class="cap">Preset</span>${field(m.preset,{dd:1,w:m.pw||200})}<span class="btn sm sq">${icon('save',12)}</span>${m.extra||''}<span class="grow"></span><span class="msb3"><i class="m">M</i><i class="s">S</i><i class="b">B</i></span>${seg(['Small view','Full view'],1)}<span class="btn sm">${icon('help',12)}Module help</span><span class="btn sm sq">${icon('chevD',12)}</span></div>`;
}

// ---------- sample editor (same component wherever it opens) ----------
const BREAK=[[0,'K'],[2,'H'],[4,'S'],[6,'H'],[7,'g'],[10,'K'],[12,'S'],[14,'H'],[16,'K'],[18,'H'],[20,'S'],[22,'H'],[23,'g'],[26,'K'],[28,'S'],[30,'H']];
const BK={K:[1,3.400],S:[.86,2.200],H:[.42,5.500],g:[.3,4.800]};
function breakPath(seed,w,h){
  const r=rng(seed),n=Math.floor(w/2),mid=h/2;let up=[],dn=[];
  for(let i=0;i<n;i++){const t=i/n*32;let env=.02;
    for(const [s,k] of BREAK){if(s>t)break;const d=t-s;env+=BK[k][0]*Math.exp(-d*BK[k][1])*(d<.07?d/.07:1)}
    const a=Math.min(1,env)*(.62+.38*r())*mid*.97;
    up.push(`${i*2} ${(mid-a).toFixed(1)}`);dn.push(`${i*2} ${(mid+a*(.8+.2*r())).toFixed(1)}`)}
  return `M${up.join('L')}L${dn.reverse().join('L')}Z`;
}
// o:{w,ch,c,name,sub,mono,path(seed,w,h),beats,secs,sel:[a,b],loop:[a,b],xf,slices:[..],selSlice,play,zc,found,tool,loopMode,info:[..],rec}
function sampleEditor(o){
  const w=o.w,chs=o.mono?['Mono']:['L','R'],pc=x=>(x*100).toFixed(3)+'%';
  const B=(t,ic)=>`<span class="btn sm">${ic?icon(ic,11):''}${t}</span>`;
  let rul='',gl='';
  for(let i=0;i<o.beats;i++){const bar=i%4===0;rul+=`<span class="${bar?'b':''}" style="left:${pc(i/o.beats)}">${Math.floor(i/4)+1}.${i%4+1}</span>`;gl+=`<span class="gl ${bar?'b':''}" style="left:${pc(i/o.beats)}"></span>`}
  let mk='';
  (o.slices||[]).forEach((t,i)=>{const on=i===o.selSlice;if(on){const e=o.slices[i+1]==null?1:o.slices[i+1];mk+=`<span class="sed-slc" style="left:${pc(t)};width:${pc(e-t)}"></span>`}
    mk+=`<span class="sed-mk" style="left:${pc(t)};--mc:${on?'var(--sel)':'var(--wc)'}"><b>${i+1}</b></span>`});
  if(o.loop){mk+=`<span class="sed-mk lp" style="left:${pc(o.loop[0])};--mc:var(--ok)"><b>LOOP START</b></span><span class="sed-mk lp end" style="left:calc(${pc(o.loop[1])} - 2px);--mc:var(--ok)"><b>LOOP END</b></span>`;
    if(o.xf)mk+=`<svg class="sed-xf" style="left:calc(${pc(o.loop[1])} - ${o.xf}px)" width="${o.xf}" height="26" viewBox="0 0 ${o.xf} 26"><path d="M0 1L${o.xf} 25M0 25L${o.xf} 1" stroke="var(--ok)" stroke-width="1.500" fill="none"/><path d="M0 1L${o.xf} 25V1Z" fill="var(--ok)" opacity=".14"/></svg>`}
  if(o.sel)mk+=`<span class="sed-sel" style="left:${pc(o.sel[0])};width:${pc(o.sel[1]-o.sel[0])}"></span>`;
  if(o.play!=null)mk+=`<span class="sed-ph" style="left:${pc(o.play)}"></span>`;
  if(o.zc)mk+=`<div class="tt" style="left:${pc(o.zc[0])};top:${o.zc[2]||40}px;margin-left:8px">${o.zc[1]}</div>`;
  const wv=(seed,h,fill)=>`<svg class="ch" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"><path d="${o.path(seed,w,h)}" style="fill:${fill||'var(--wc)'}"/></svg>`;
  return `<div class="sed" style="--c:${o.c};width:${w+2}px">
   <div class="sed-title">${icon('wave',14)}<b>Sample editor</b><span class="mono" style="color:var(--ink2)">${o.name}</span>${o.sub?`<span class="dim">${o.sub}</span>`:''}<span class="grow"></span><span class="dim">${icon('lock',12)}</span><span class="dim">The original file on disk is never changed unless you choose to save over it</span><span class="btn sm">${icon('save',11)}Save a copy...</span></div>
   <div class="sed-bar">${seg(['Select','Loop','Slices'],o.tool||0)}<span class="sep"></span><span class="btn sm sq">${icon('undo',12)}</span><span class="btn sm sq" style="transform:scaleX(-1)">${icon('undo',12)}</span><span class="sep"></span>${B('Trim')}${B('Cut','scissors')}${B('Copy')}${B('Paste')}<span class="sep"></span>${B('Fade in')}${B('Fade out')}${B('Reverse')}${B('Normalise')}${B('Gain...')}<span class="sep"></span>${B('Rate / bit depth...')}<span class="grow"></span><span class="btn sm ${o.rec?'red':''}">${o.rec?'':'<span class="led rec"></span>'}Record into slot</span></div>
   <div class="sed-bar">${sw(true)}<span>Snap to zero crossings</span><span class="sep"></span><span class="dim">Loop</span>${seg(['Off','Forward','Ping-pong'],o.loopMode==null?1:o.loopMode)}<span class="dim">Crossfade</span>${field(o.xfText||'12',{unit:'ms',w:64,mono:1})}<span class="sep"></span><span class="dim">Slice markers</span>${B('Find automatically')}<span class="dim">Sensitivity</span>${hfader(o.sens==null?.62:o.sens,84)}<span class="chip">${o.found||'none'}</span><span class="grow"></span><span class="btn sm sq">${icon('minus',11)}</span><span class="btn sm">Fit</span><span class="btn sm sq">${icon('plus',11)}</span></div>
   <div class="sed-view"><div class="sed-ov">${wv(o.seed,o.ov||30,'var(--ink4)')}<span class="vp" style="left:1px;right:1px"></span></div>
     <div class="sed-rul">${rul}<em>${o.secs}</em></div>
     <div class="sed-wave">${gl}${chs.map((c,i)=>`<span class="chl" style="top:${Math.round(i*(o.ch+1)+o.ch/2-20)}px">${c}</span>`).join('')}${chs.map((c,i)=>wv(o.seed+i*11,o.ch)).join('')}${mk}</div></div>
   <div class="sed-info">${o.info.map((t,i)=>`${i?'<span style="color:var(--m4)">|</span>':''}<span>${t}</span>`).join('')}</div></div>`;
}
const histList=(a,cur)=>`<div class="hist">${a.map((h,i)=>`<div class="${i===cur?'on':i>cur?'re':''}">${icon(i===cur?'chevR':i>cur?'undo':'check',11)}${h[0]}<small>${h[1]||''}</small></div>`).join('')}</div>`;

// ---------- looper slots ----------
function looperSlots(slots,ww){
  return `<div class="lslots"><div class="lhead"><span></span><span>Slot</span><span>State</span><span>Loop</span><span>Length</span><span>Transport / clear, undo / speed</span><span>Volume</span></div>
  ${slots.map((s,i)=>{const e=!s.kind;const st={play:['play','Playing','<span class="led on"></span>'],dub:['dub','Overdubbing','<span class="led" style="background:#fff"></span>'],stop:['stop','Stopped','']}[s.st];
    return `<div class="lslot ${s.sel?'sel':''} ${e?'empty':''}"><span class="n">${i+1}</span><b style="${e?'font-weight:300':''}">${s.name||'Empty'}</b>
    <span>${st?`<span class="lst ${st[0]}">${st[2]}${st[1]}</span>`:'<span class="dim">-</span>'}</span>
    <span class="wv">${e?'Press record to capture a loop':`${wave(s.seed,ww,35,s.kind,`color-mix(in srgb,${C.orange} 62%,var(--ink))`,s.hits)}${s.st==='dub'?`<span class="od" style="width:${s.ph*100}%"></span>`:s.st==='play'?`<span class="ph" style="left:${s.ph*100}%"></span>`:''}`}</span>
    <span class="mono dim">${s.len||'-'}</span>
    <span class="lb5"><span class="btn sm r ${s.st==='dub'?'':''}">${icon('rec',10)}</span><span class="btn sm g ${s.st==='play'?'on':''}">${icon('play',10)}</span><span class="btn sm ${s.st==='dub'?'lit':''}">DUB</span><span class="btn sm ${s.st==='stop'?'on':''}">${icon('stop',10)}</span><span class="gapx"></span><span class="btn sm">${icon('trash',11)}</span><span class="btn sm">${icon('undo',11)}</span><span class="gapx"></span><span class="btn sm ${s.half?'lit':''}">1/2</span><span class="btn sm ${s.dbl?'lit':''}">x2</span><span class="btn sm ${s.rev?'lit':''}">REV</span></span>
    <span>${hfader(e?0:s.vol,78,e?C.grey:C.orange)}</span></div>`}).join('')}</div>`;
}

// mini keyboard with split zones, for the keyboard target card
function kbdSplit(w){
  const n=28,kw=w/n,h=30;let s='';
  for(let i=0;i<n;i++)s+=`<rect x="${(i*kw).toFixed(1)}" y="0" width="${(kw-1).toFixed(1)}" height="${h}" rx="1.500" fill="var(--cap1)" stroke="var(--m5)" stroke-width=".8"/>`;
  for(let i=0;i<n-1;i++){if([0,1,3,4,5].includes(i%7))s+=`<rect x="${((i+1)*kw-kw*.3).toFixed(1)}" y="0" width="${(kw*.6).toFixed(1)}" height="${h*.6}" rx="1" fill="var(--ink)"/>`}
  const z=(a,b,c,t,y)=>`<rect x="${(a*kw).toFixed(1)}" y="${y}" width="${((b-a)*kw-1).toFixed(1)}" height="16" rx="4" style="fill:color-mix(in srgb,${c} 26%,var(--m0));stroke:${c}"/><text x="${((a+b)/2*kw).toFixed(1)}" y="${y+11.500}" text-anchor="middle" font-size="10" font-weight="500" fill="var(--ink)">${t}</text>`;
  return `<svg width="${w}" height="${h+42}" viewBox="0 0 ${w} ${h+42}" style="display:block;font-family:Montserrat">${s}${z(0,14,C.blue,'C1 - B2  Bass synth',h+5)}${z(14,28,C.violet,'C3 - B4  Keys',h+5)}${z(21,28,C.teal,'layer: + Bass synth',h+24)}</svg>`;
}
