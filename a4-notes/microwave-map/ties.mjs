import { readFileSync } from 'node:fs'; import vm from 'node:vm';
const h=readFileSync(new URL('./page.html', import.meta.url),'utf8'); const c={}; c.globalThis=c; vm.createContext(c); vm.runInContext(h.match(/<script id="a4-core">([\s\S]*?)<\/script>/)[1],c); const A=c.A4;
let pairs=0,ties=0,ex=[];
for(let o=0;o<64;o++){const g=A.build(o);for(let s=0;s<64;s++){const r=A.analyze(g,s);for(let d=0;d<64;d++)if(r[d]){pairs++;if(r[d].delta===0){ties++;if(ex.length<3)ex.push(`owner ${A.name(o)} ${A.name(s)}->${A.name(d)} =${r[d].ring.ms}`);}}}}
console.log({owners:64,pairs,ties,ex});
