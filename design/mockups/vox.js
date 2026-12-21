// Vocal synth drafts (D01 to D04): the small project they share. Loaded after ui.js and mod.js.
function voxGraph(c,o){
  const ov=o.ov||0;
  const mods=[
   {id:'voice',x:70,y:150,w:212,h:118,name:'Miku',type:'source',icon:'mic',sub:'Vocal synth',c,lvl:o.lvl==null?.0:o.lvl,cpu:'1.6',sel:true,
    knobs:[K('Size',o.size==null?.42:o.size),K('Effort',o.effort==null?.5:o.effort),K('Morph',o.morph==null?.5:o.morph,{text:o.morphText||'400ms'}),K('Overtn',ov,ov?{text:o.harm,mod:[.2,.75,ov]}:{})]},
   {id:'lfo',x:70,y:400,name:'Slow mouth',type:'mod',sub:'LFO - 1 target',c:C.violet,lvl:.6,cpu:'0.1',h:112,
    body:`<svg width="64" height="34" viewBox="0 0 64 34"><path d="M2 17C8 -3 18 -3 24 17S40 37 46 17 56 5 62 9" fill="none" stroke="${C.violet}" stroke-width="2" stroke-linecap="round"/></svg>${knob({v:.7,size:28,color:C.violet,label:'Cycle',text:'2 bars'})}`},
   {id:'pad',x:70,y:600,name:'Pad',type:'source',sub:'Simple synth',c:C.blue,lvl:o.lvl?.4:0,cpu:'3.1',knobs:[K('Cutoff',.6),K('Attack',.75),K('Release',.8)]},
   {id:'verb',x:420,y:36,name:'Hall',type:'effect',sub:'Reverb',c:C.teal,lvl:o.lvl?.35:0,cpu:'4.2',knobs:[K('Size',.8),K('Damp',.4),K('Mix',.35)]},
   {id:'out',x:760,y:330,name:'Main out',type:'sink',sub:'Scarlett 4i4 - Out 1+2',c:C.grey,lvl:o.lvl?.6:0,cpu:'0.1',w:196,h:122,inY:62,
    body:`<div class="row" style="gap:10px">${vu2(o.lvl?.6:0,o.lvl?.56:0,52,7)}<div class="col" style="gap:2px"><span class="cap">Peak</span><b class="mono">${o.lvl?'-7.4 dB':'-inf dB'}</b><span class="cap">Loudness</span><b class="mono">${o.lvl?'-18.0 LUFS':'-'}</b></div></div>`},
  ];
  const links=[{a:'voice',b:'verb'},{a:'verb',b:'out'},{a:'voice',b:'out',label:'-6.0 dB'},{a:'pad',b:'out'},{a:'lfo',b:'voice',kind:'ctl',bx:o.lfoTo||78,by:118,bdy:90}];
  return {mods,links};
}
