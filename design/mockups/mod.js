// Module editor family: project graph data, full module view, layout checker. Loaded after ui.js.

// wires must not pass behind modules: node -e check uses this
function gcheck(mods,links){
  const M={};mods.forEach(m=>M[m.id]=m);const out=[];
  links.forEach(l=>{const a=M[l.a],b=M[l.b];
    let x1=a.x+(a.w||164),y1=a.y+(l.ay||a.outY||46),x2=b.x,y2=b.y+(l.by||b.inY||46),c1,c2;
    if(l.bx!=null){x2=b.x+l.bx;y2=b.y+(l.by||0);const dx=Math.max(36,Math.abs(x2-x1)*.45);c1=[x1+dx,y1];c2=[x2,y2+(l.bdy||60)]}
    else{const dx=Math.max(36,Math.abs(x2-x1)*.45);c1=[x1+dx,y1];c2=[x2-dx,y2]}
    for(let i=1;i<40;i++){const t=i/40,u=1-t;
      const x=u*u*u*x1+3*u*u*t*c1[0]+3*u*t*t*c2[0]+t*t*t*x2,y=u*u*u*y1+3*u*u*t*c1[1]+3*u*t*t*c2[1]+t*t*t*y2;
      for(const m of mods){if(m===a||m===b)continue;if(x>m.x-6&&x<m.x+(m.w||164)+6&&y>m.y-6&&y<m.y+(m.h||104)+6){out.push(`${l.a}->${l.b} behind ${m.id}`);i=99;break}}}
  });
  return [...new Set(out)];
}

const K=(label,v,o)=>Object.assign({label,v},o||{});
function ltEarly(X,sel){
  const mods=[
   {id:'kick',x:X[0],y:56,name:'Kick',type:'source',sub:'Drum synth',c:C.orange,lvl:.72,cpu:'0.8',knobs:[K('Tune',.3),K('Decay',.55),K('Punch',.7)]},
   {id:'snare',x:X[0],y:196,name:'Snare',type:'source',sub:'Drum synth',c:C.orange,lvl:.4,cpu:'0.7',knobs:[K('Tune',.5),K('Snap',.4),K('Noise',.6)]},
   {id:'hats',x:X[0],y:336,name:'Hats',type:'source',sub:'Sample player',c:C.yellow,lvl:.35,cpu:'0.5',knobs:[K('Vol',.6),K('Decay',.25),K('Pitch',.5,{bi:1})]},
   {id:'bass',x:X[0],y:516,name:'Bass',type:'source',sub:'Simple synth',c:C.blue,lvl:.66,cpu:'2.1',knobs:[K('Cutoff',.35),K('Reso',.32),K('Glide',.2)]},
   {id:'pad',x:X[0],y:676,name:'Pad',type:'source',sub:'Simple synth',c:C.violet,lvl:.5,cpu:'3.4',knobs:[K('Cutoff',.6),K('Attack',.75),K('Release',.8)]},
   {id:'dbus',x:X[1],y:196,name:'Drum bus',type:'effect',sub:'Compressor',c:C.orange,lvl:.7,cpu:'0.6',knobs:[K('Thresh',.45),K('Ratio',.3),K('Gain',.6)]},
   {id:'echo',x:X[2],y:496,name:'Echo',type:'effect',sub:'Echo / delay',c:C.teal,lvl:.3,cpu:'0.9',h:118,knobs:[K('Time',.375,{text:'3/16'}),K('Fback',.45,{text:'45%'}),K('Mix',.3,{text:'30%'})]},
   {id:'verb',x:X[2],y:676,name:'Reverb',type:'effect',sub:'Reverb',c:C.teal,lvl:.25,cpu:'4.2',knobs:[K('Size',.7),K('Damp',.5),K('Mix',.25)]},
   {id:'out',x:X[3],y:316,name:'Main out',type:'sink',sub:'Scarlett 4i4 - Out 1+2',c:C.grey,lvl:.74,cpu:'0.1',w:196,h:122,inY:62,body:`<div class="row" style="gap:10px">${vu2(.74,.7,52,7)}<div class="col" style="gap:2px"><span class="cap">Peak</span><b class="mono">-3.1 dB</b><span class="cap">Loudness</span><b class="mono">-14.2 LUFS</b></div></div>`},
  ];
  mods.forEach(m=>{if(m.id===sel)m.sel=true});
  const links=[{a:'kick',b:'dbus'},{a:'snare',b:'dbus'},{a:'hats',b:'dbus',label:'-4.5 dB'},{a:'dbus',b:'out',comp:true},{a:'bass',b:'out'},{a:'bass',b:'echo',label:'-12 dB',gate:true,shut:true},{a:'pad',b:'echo',mute:true},{a:'pad',b:'verb'},{a:'echo',b:'out'},{a:'verb',b:'out',gate:true,lim:true}];
  return {mods,links};
}

// one parameter cell in the full module view
const param=(label,v,text,o)=>`<span class="pcell ${o&&o.hot?'hot':''}">${knob(Object.assign({v,size:40,label,text},o||{}))}</span>`;
function envGraph(a,d,s,r,c){const w=250,h=46,x1=6+a*60,x2=x1+10+d*70,x3=x2+60,x4=x3+10+r*70,ys=h-4-s*(h-10);
  return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" style="display:block"><path d="M6 ${h-4}L${x1} 6L${x2} ${ys}L${x3} ${ys}L${x4} ${h-4}" fill="color-mix(in srgb,${c} 18%,transparent)" stroke="${c}" stroke-width="1.800" stroke-linejoin="round"/><g fill="var(--m0)" stroke="${c}" stroke-width="1.500"><circle cx="${x1}" cy="6" r="3"/><circle cx="${x2}" cy="${ys}" r="3"/><circle cx="${x3}" cy="${ys}" r="3"/><circle cx="${x4}" cy="${h-4}" r="3"/></g></svg>`}
const pcard=(title,body,extra)=>`<div class="pcard"><div class="cap row"><span>${title}</span><span class="grow"></span>${extra||''}</div><div class="pbody">${body}</div></div>`;
