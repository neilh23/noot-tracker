// Voice tuner drafts (E01, E02): the recording they share. Loaded after ui.js.
// A line of a song, 16 beats long. Each note that was found in it: from and to (in beats), the pitch that was
// sung, the pitch it plays at now, how strong it is, and the syllable (only to make the pictures easy to follow).
const NAMES=['C','C#','D','D#','E','F','F#','G','G#','A','A#','B'];
const noteName=n=>NAMES[((n%12)+12)%12]+(Math.floor(n/12)-1);
const SUNG=[
 [0.10,0.92,57.28,57,.8,'pa'],[1.02,1.90,59.72,60,.85,'per'],[2.05,3.86,64.35,64,1,'cranes'],
 [4.12,4.62,62.30,62,.7,'fold'],[4.66,5.40,60.62,60,.75,'ed'],[5.55,6.35,58.64,59,.8,'in'],[6.42,7.75,56.70,57,.9,'two'],
 [8.08,8.90,63.60,64,.85,'one'],[9.00,9.85,65.55,65,.8,'for'],[10.02,11.80,66.55,67,1,'me'],
 [12.15,12.62,64.30,64,.7,'one'],[12.70,13.35,62.35,62,.75,'for'],[13.45,15.60,60.40,60,.95,'you'],
];
// Breath, and sounds with no pitch: s, t, f, k.
const NOPITCH=[[0,.10],[.94,1.02],[3.86,4.12],[5.42,5.55],[7.75,8.08],[11.82,12.15],[15.6,15.9]];
// How the pitch of a note moves while it is sung, in semitones from its middle: a slide in, a slow drift, vibrato.
function bend(n,t,keep){
  const u=(t-n[0])/(n[1]-n[0]),long=n[1]-n[0]>1.2;
  const slide=-.75*Math.exp(-u*9)*(n[5]==='me'?1.7:1);
  const drift=.28*Math.sin(u*3.1+n[2])*(u);
  const vib=long?Math.max(0,Math.min(1,(u-.35)*3))*.34*Math.sin((t-n[0])*Math.PI*2*3.4):.05*Math.sin(t*23);
  const k=keep||{slide:1,drift:1,vib:1};
  return slide*k.slide+drift*k.drift+vib*k.vib;
}
// How loud a note is at a place in it, from 0 to 1.
const swell=(n,u)=>n[4]*Math.min(1,u*9,(1-u)*5)*(.8+.2*Math.sin(u*7+n[2]*3));
