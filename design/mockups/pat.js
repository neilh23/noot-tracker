// Pattern editor family: tracker grid builder. Loaded after ui.js.
const CWID={note:3,inst:2,vol:2,pan:2,dly:2,fin:3,fx:3,par:2,chn:2,cnd:3};
const EMP={note:'---',inst:'..',vol:'..',pan:'..',dly:'..',fin:'...',fx:'...',par:'..',chn:'..',cnd:'...'};
// o.vari={over:{'row:col':1},out:{'row:col':1}} draws a variation: everything from the original is a ghost, overwrites are full strength, left-out notes are struck through
// pgrid({cols:[{k,l}|{k:'gap'}],groups:[{name,n,c,icon}],data:{row:[...]},from,to,rpb,bpb,rh,fs,cur:[r,c],play,sel:[r0,r1,c0,c1],rn,strong:[pcs]})
function pgrid(o){
  const fs=o.fs||14,cw=fs*0.602,rh=o.rh||24,from=o.from||0,bpb=o.bpb||4;
  const wOf=c=>c.k==='gap'?19:Math.round((c.ch||CWID[c.k])*cw)+12;
  const rnw=o.rn===false?0:40;
  let width=rnw+o.cols.reduce((a,c)=>a+wOf(c),0);
  let g='';
  if(o.groups){let i=0;g=`<div class="pgroups">${rnw?`<span style="width:${rnw}px;border-top-color:transparent;background:none;padding:0"></span>`:''}`;
    o.groups.forEach(gr=>{let w=0;for(let k=0;k<gr.n;k++){w+=wOf(o.cols[i++])}g+=`<span style="width:${w}px;--c:${gr.c}">${gr.icon?icon(gr.icon,12):''}${gr.name}${gr.note?`<i style="font:300 10px Montserrat;color:var(--ink3);font-style:normal">${gr.note}</i>`:''}</span>`});g+='</div>'}
  let head=`<div class="phead">${rnw?'<span class="prn"></span>':''}${o.cols.map(c=>c.k==='gap'?'<span class="pgap" style="height:22px"></span>':`<span class="pc" style="width:${wOf(c)}px">${c.l||''}</span>`).join('')}</div>`;
  let rows='';
  for(let r=from;r<o.to;r++){
    const d=o.data[r]||[];
    const cls=(r%(o.rpb*bpb)===0?'bar':r%o.rpb===0?'beat':'')+(o.play===r?' play':'')+(o.cur&&o.cur[0]===r?' cur':'');
    rows+=`<div class="prow ${cls}">${rnw?`<span class="prn">${String(r).padStart(2,'0')}</span>`:''}`;
    o.cols.forEach((c,i)=>{
      if(c.k==='gap'){rows+='<span class="pgap"></span>';return}
      const v=d[i],isCur=o.cur&&o.cur[0]===r&&o.cur[1]===i,inSel=o.sel&&r>=o.sel[0]&&r<=o.sel[1]&&i>=o.sel[2]&&i<=o.sel[3];
      const vk=r+':'+i,vc=o.vari?(o.vari.out[vk]?'lo':o.vari.over[vk]?'ov':v?'gh':''):'';
      rows+=`<span class="pc ${c.k} ${v?'':'e'} ${v==='OFF'||v==='CUT'?'off':''} ${vc} ${isCur?'csr':''} ${inSel?'selc':''}" style="width:${wOf(c)}px">${v||EMP[c.k]}</span>`});
    rows+='</div>';
  }
  return {width,html:`<div class="pg" style="--fs:${fs}px;--rh:${rh}px;width:${width}px;flex:none">${g}${head}${rows}</div>`};
}
// merge per-track sparse data into one row map: tracks=[{at:colIndex,rows:{r:[...]}}]
function pmerge(tracks){const out={};tracks.forEach(t=>{Object.keys(t.rows).forEach(r=>{out[r]=out[r]||[];t.rows[r].forEach((v,i)=>{if(v)out[r][t.at+i]=v})})});return out}
const patList=(title,items)=>`<div class="sec"><span class="cap">${title}<span class="grow"></span><span class="btn sm sq ghost">${icon('plus',11)}</span></span><div class="list plist">${items.map(p=>`<div class="li ${p.on?'on':''} ${p.v?'var':''}" style="--c:${p.c}">${p.v?'':'<span class="sw8"></span>'}<span>${p.n}</span><small>${p.m||''}</small></div>`).join('')}</div></div>`;
const ck=(on,label,n)=>`<div class="ckrow">${cb(on)}<span>${label}</span>${n?`<span class="n">${n}</span>`:''}</div>`;
const stepper=(v,w)=>`<span class="row" style="gap:3px"><span class="btn sm sq">${icon('minus',10)}</span>${field(v,{w:w||44,mono:1,style:'justify-content:center;text-align:center'})}<span class="btn sm sq">${icon('plus',10)}</span></span>`;
const FXHELP=[['Axy','Arpeggio: note, +x, +y semitones'],['Uxx','Slide pitch up'],['Dxx','Slide pitch down'],['Gxx','Glide to this note'],['Vxy','Vibrato: speed x, depth y'],['Txy','Tremolo: speed x, depth y'],['Rxy','Retrigger every y ticks'],['Cxx','Cut the note after xx ticks'],['Qxx','Delay the note by xx ticks'],['Oxx','Start sample at offset xx'],['B00','Play the sample backwards'],['Sxy','Stutter a slice x times (slicer)']];
