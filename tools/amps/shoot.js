// uso: node web.js  URL|archivo.html  salida.png  W H   (fondo transparente) ; o  eval archivo.js
const fs=require('fs'),path=require('path'),http=require('http'),{spawn}=require('child_process');const sl=t=>new Promise(r=>setTimeout(r,t));
(async()=>{const jobs=JSON.parse(fs.readFileSync(process.argv[2]));const S=path.resolve(__dirname,'..');
const srv=http.createServer((q,r)=>{if(q.method==='POST'){const b=[];q.on('data',d=>b.push(d));q.on('end',()=>{fs.writeFileSync(S+q.url,Buffer.concat(b));r.end()});return}
const f=S+decodeURIComponent(q.url.split('?')[0]);if(!fs.existsSync(f)){r.writeHead(404);return r.end()}const t={'.html':'text/html; charset=utf-8','.png':'image/png','.webp':'image/webp','.avif':'image/avif','.svg':'image/svg+xml','.js':'text/javascript','.woff2':'font/woff2','.ttf':'font/ttf'}[path.extname(f)]||'application/octet-stream';r.writeHead(200,{'content-type':t});r.end(fs.readFileSync(f))}).listen(8095);
const prof=fs.mkdtempSync(S+'/prof');const p=spawn(process.env.HOME+'/.cache/sutge-chrome/run.sh',[prof],{stdio:'ignore',detached:true});
try{let l;for(let i=0;i<60&&!l;i++){await sl(250);try{l=(await(await fetch('http://127.0.0.1:9333/json/list')).json()).find(t=>t.type==='page')}catch{}}
const ws=new WebSocket(l.webSocketDebuggerUrl);await new Promise(r=>ws.onopen=r);let n=0;const w={};ws.onmessage=m=>{const d=JSON.parse(m.data);if(d.id)w[d.id]?.(d);else if(d.method==='Runtime.exceptionThrown')console.log('ERR',d.params.exceptionDetails.exception?.description?.slice(0,400))};
const c=(method,params={})=>new Promise(r=>{w[++n]=r;ws.send(JSON.stringify({id:n,method,params}))});await c('Runtime.enable');await c('Page.enable');await c('Emulation.setDefaultBackgroundColorOverride',{color:{r:0,g:0,b:0,a:0}});
for(const j of jobs){await c('Emulation.setDeviceMetricsOverride',{width:j.w||800,height:j.h||600,deviceScaleFactor:1,mobile:false});await c('Page.navigate',{url:'http://127.0.0.1:8095/'+j.page});
for(let i=0;i<100;i++){await sl(100);const r=await c('Runtime.evaluate',{expression:'document.readyState==="complete"&&(window.done!==false)',returnByValue:true});if(r.result.result?.value)break}await sl(80);
if(j.out){const r=await c('Page.captureScreenshot',{format:'png'});fs.writeFileSync(S+'/'+j.out,Buffer.from(r.result.data,'base64'))}}
}finally{try{process.kill(-p.pid)}catch{}await sl(300);fs.rmSync(prof,{recursive:true,force:true})}process.exit(0)})();
