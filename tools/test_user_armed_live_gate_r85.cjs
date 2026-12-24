// Isolated exact-release live acceptance. Click the in-window button to arm; no automatic refocus.
"use strict";
const A=require("node:assert/strict"),C=require("node:crypto"),FS=require("node:fs"),P=require("node:path"),OS=require("node:os");
const {spawn}=require("node:child_process"),H=require("node:http"),{setTimeout:wait}=require("node:timers/promises");
const argv=process.argv.slice(2), opt=(n,d)=>argv.find(a=>a.startsWith("--"+n+"="))?.slice(n.length+3)||d;
// Pure helpers: self-test does not open Chrome or touch a GPU.
function frameStats(values) {
 const x=values.filter(v=>Number.isFinite(v)&&v>0), n=x.length;
 if(!n)return {frames:0,ms:0,fps:0,p95:null,p99:null,over50:0};
 const sorted=[...x].sort((a,b)=>a-b),sum=x.reduce((a,b)=>a+b,0);
 return {frames:n,ms:sum,fps:n*1000/sum,p95:sorted[Math.min(n-1,Math.floor(n*.95))],
   p99:sorted[Math.min(n-1,Math.floor(n*.99))],over50:x.filter(v=>v>50.1).length};
}
function assessLive(raw,seconds){
 const f=frameStats(raw.frames||[]),h=frameStats((raw.hud||[]).map(x=>x.frame_ms));
 const rows=raw.hud||[],real=rows.filter(x=>x.playing&&/^(virtualdj|virtualdj\+audio)$/i.test(x.source||""));
 const pcm=real.filter(x=>x.audio===true).length,control=real.filter(x=>x.control===true).length;
 const reasons=[],failures=[],ms=seconds*1000;
 // Lifecycle log is authoritative even if every sampled HUD was visible.
 if(raw.status!=="complete")reasons.push(raw.reason||"intervalo incompleto");
 if((raw.events||[]).some(e=>e.sample&&(!e.visible||!e.focus)))reasons.push("foco/visibilidade interrompidos");
 if(!Number.isFinite(raw.elapsed)||raw.elapsed<ms||raw.elapsed>ms+500||f.ms<ms-500||f.ms>ms+500)reasons.push("duração inválida");
 if(rows.length<Math.max(10,Math.floor(seconds*8)))failures.push("amostras distintas do engine insuficientes");
 if(!rows.length||real.length/rows.length<.95||pcm/rows.length<.95||control/rows.length<.95)reasons.push("sinal real PCM/controle insuficiente");
 if(raw.watchdog)failures.push("watchdog WebGPU");
 if(f.fps<58||f.p95===null||f.p95>20)failures.push("rAF abaixo do gate");
 if(f.over50>Math.max(1,Math.floor(ms/20000)))failures.push("intervalos acima de 50 ms");
 if(h.fps<55||h.p95===null||h.p95>22)failures.push("engine abaixo do gate");
 return {status:reasons.length?"inconclusive":failures.length?"fail":"pass",reasons,failures,raf:f,engine:h,hud:rows.length,real:real.length,pcm,control,states:[...new Set(real.map(r=>r.state))],cameras:[...new Set(real.map(r=>r.camera))],events:raw.events,elapsed:raw.elapsed,watchdog:raw.watchdog};
}
if(argv.includes("--self-test")){
 const seconds=30,frames=Array(1800).fill(1000/60),hud=Array.from({length:500},()=>({playing:true,source:"virtualdj+audio",audio:true,control:true,frame_ms:1000/60}));
 const good={status:"complete",frames,hud,elapsed:30000,events:[{sample:true,visible:true,focus:true}],watchdog:false};
 A.equal(assessLive(good,seconds).status,"pass");
 A.equal(assessLive({...good,events:[...good.events,{sample:true,visible:false,focus:false},{sample:true,visible:true,focus:true}]},seconds).status,"inconclusive");
 A.equal(assessLive({...good,events:[{sample:true,visible:true,focus:false}]},seconds).status,"inconclusive");
 A.equal(assessLive({...good,elapsed:64000},seconds).status,"inconclusive");
 A.equal(assessLive({...good,status:"deadline",reason:"host timeout"},seconds).status,"inconclusive");
 A.equal(assessLive({...good,hud:hud.slice(0,118)},seconds).status,"fail");
 A.equal(assessLive({...good,hud:hud.map(x=>({...x,frame_ms:25}))},seconds).status,"fail");
 A.equal(assessLive({...good,hud:hud.map(x=>({...x,control:false}))},seconds).status,"inconclusive");
 A.equal(assessLive({...good,watchdog:true},seconds).status,"fail");
 A.equal(assessLive({...good,frames:Array(900).fill(1000/30)},seconds).status,"fail");
 // Test real page state-machine code with a fake clock and event targets.
 const vm=require("node:vm");
 function mockGate(){
  let time=0,queue=[],docEvents={},windowEvents={},buttonEvents={},shown=true,focused=true;
  const button={textContent:"",style:{},addEventListener:(k,v)=>buttonEvents[k]=v};
  const document={get visibilityState(){return shown?"visible":"hidden"},hasFocus:()=>focused,body:{innerText:"",append:()=>{}},createElement:()=>button,addEventListener:(k,v)=>docEvents[k]=v};
  const window={__festivalLastHud:{playing:true,source:"virtualdj+audio",audio_detail_live:true,control_detail_live:true,frame_ms:16.67},addEventListener:(k,v)=>windowEvents[k]=v};
  vm.runInNewContext("("+armPage.toString()+")(30)",{window,document,performance:{now:()=>time},requestAnimationFrame:f=>queue.push(f)});
  return {g:window.__festivalNativeGate,click:()=>buttonEvents.click({isTrusted:true}),advance:ms=>{time+=ms;window.__festivalLastHud={...window.__festivalLastHud};const q=queue;queue=[];q.forEach(f=>f(time));},
   hide:()=>{shown=false;focused=false;docEvents.visibilitychange({type:"visibilitychange"});},show:()=>{shown=true;focused=true;docEvents.visibilitychange({type:"visibilitychange"});},
   blur:()=>{focused=false;windowEvents.blur({type:"blur"});},focus:()=>{focused=true;windowEvents.focus({type:"focus"});}};
 }
 let g=mockGate();g.click();g.advance(2001);A.equal(g.g.status,"sampling");g.advance(17);g.hide();g.show();g.advance(17);A.equal(g.g.status,"interrupted");
 g=mockGate();g.click();g.advance(2001);g.blur();g.focus();A.equal(g.g.status,"interrupted");
 g=mockGate();g.click();g.hide();g.show();A.equal(g.g.status,"waiting");g.click();g.advance(2001);for(let i=0;i<1801;i++)g.advance(1000/60);A.equal(g.g.status,"complete");A.equal(assessLive(g.g,30).status,"pass");
 console.log("PASS live lifecycle/release gate self-test (13 cases)");process.exit(0);
}
const roots=argv.filter(s=>!s.startsWith("--")).map(p=>FS.realpathSync(P.resolve(p)));
A(roots.length>0&&roots.length<=2,"Specify candidate directory and optional baseline directory");
const mode="live-gate",seconds=Number(opt("seconds","30")),out=P.resolve(opt("out","festival-live-gate"));
A(Number.isInteger(seconds)&&seconds>=30&&seconds<=60,"30–60 second test");
const soft=false, strict=true,visible=argv.includes("--visible");
const armWait=Number(opt("arm-wait","90"));A(armWait>=30&&armWait<=120&&visible,"Explicit visible, 30–120 second arming deadline required.");
const backend=opt("backend","webgpu");
A(["webgpu","webgl2"].includes(backend) && (backend==="webgpu"||soft&&!strict),"WebGL2 allowed only in software diagnostics");
const width=Number(opt("width","1920")),height=Math.round(width*9/16);
A(Number.isInteger(width)&&width>=640&&width<=3840);
A(width===1920&&backend==="webgpu"&&roots.length===2,"Exact baseline + candidate, native 1080p hardware WebGPU only.");
const expectedNew=opt("expected-new",""),expectedStock=opt("expected-stock","");
function verifyRevision(root,expected,label) {
 if(!expected)return null;
 A(/^[0-9a-f]{40}$/.test(expected),label+" expected SHA must be complete");
 const rev=P.join(root,"revision.txt"),html=FS.readFileSync(P.join(root,"index.html"),"utf8");
 if(FS.existsSync(rev))A.equal(FS.readFileSync(rev,"utf8").trim(),expected,label+" revision mismatch");
 else{
  A(html.includes("./"+expected+"/show3d_webgpu.js"),label+" Pages index revision mismatch");
  A(FS.existsSync(P.join(root,expected,"show3d_webgpu_bg.wasm")),label+" revision asset missing");
 }
 return expected;
}
if(strict)A(expectedNew&&expectedStock,"Strict gate requires --expected-new and --expected-stock.");
const revisions={new:verifyRevision(roots[0],expectedNew,"candidate"),stock:roots[1]?verifyRevision(roots[1],expectedStock,"baseline"):null};
const manifestPath=opt("manifest","");
const manifestChecked={};
if(strict||argv.includes("--verify-only"))A(manifestPath,"Provide --manifest=qa_release_manifest.json for exact asset validation");
if(manifestPath){
 const manifest=JSON.parse(FS.readFileSync(manifestPath,"utf8"));
 A.equal(manifest.schema,1,"Unsupported QA asset manifest");
 for(const [label,root,expected] of [["candidate",roots[0],revisions.new],["baseline",roots[1],revisions.stock]]){
  if(!root)continue;
  A(expected,label+" requires an expected revision with manifest");
  const entry=manifest.builds?.[expected];
  A(entry&&Object.keys(entry.files||{}).length>=8,label+" manifest missing for exact revision");
  for(const [rel,meta] of Object.entries(entry.files)){
   const f=P.resolve(root,rel),r=P.relative(root,f);
   A(r!==".."&&!r.startsWith(".."+P.sep)&&!P.isAbsolute(r),"Unsafe manifest path "+rel);
   const real=FS.realpathSync(f),actual=P.relative(root,real);
   A(actual!==".."&&!actual.startsWith(".."+P.sep)&&!P.isAbsolute(actual),"Manifest file escapes site: "+rel);
   A(FS.statSync(real).size===meta.bytes,label+" size mismatch: "+rel);
   A.equal(C.createHash("sha256").update(FS.readFileSync(real)).digest("hex"),meta.sha256,label+" SHA256 mismatch: "+rel);
  }
  manifestChecked[label]=Object.keys(entry.files).length;
 }
}
if(argv.includes("--verify-only")){
 console.log(JSON.stringify({pass:"exact-asset-manifest",revisions,manifestChecked}));
 process.exit(0);
}
const chrome=opt("chrome",process.env.FESTIVAL_CHROME||["C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe","C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe","/usr/bin/chromium","/usr/bin/google-chrome"].find(FS.existsSync));
A(chrome,"Use --chrome=PATH"); roots.forEach(p=>A(FS.existsSync(P.join(p,"index.html")))); FS.mkdirSync(out,{recursive:true});
const tmp=FS.realpathSync(OS.tmpdir()),prefix="festival-signal-qa-",profile=FS.mkdtempSync(P.join(tmp,prefix));
const inside=(base,file)=>{const rel=P.relative(base,file);return rel!==".."&&!rel.startsWith(".."+P.sep)&&!P.isAbsolute(rel)};
const mime={".css":"text/css; charset=utf-8",".html":"text/html; charset=utf-8",".js":"text/javascript; charset=utf-8",".mjs":"text/javascript; charset=utf-8",".wasm":"application/wasm",".png":"image/png",".webp":"image/webp"};
const server=H.createServer((q,r)=>{
 try {
  const [,v,...p]=decodeURIComponent(new URL(q.url,"http://127.0.0.1").pathname).split("/");
  const b=roots[v==="new"?0:v==="stock"?1:2]; if(!b)return r.writeHead(404).end();
  const f=P.resolve(b,p.join("/")||"index.html");if(!inside(b,f))return r.writeHead(403).end();
  const real=FS.realpathSync(f);if(!inside(b,real))return r.writeHead(403).end();
  const st=FS.statSync(real);if(!st.isFile())return r.writeHead(404).end();
  r.writeHead(200,{"content-type":mime[P.extname(f)]||"application/octet-stream","content-length":st.size,"cache-control":"no-store"});
  if(q.method==="HEAD")return r.end();const s=FS.createReadStream(real);s.on("error",()=>r.destroy());s.pipe(r);
 }catch(e){if(!r.headersSent)r.writeHead(404);r.end();}
});
async function until(fn,ms=20000,label="condition",step=100){
 const end=Date.now()+ms;
 while(Date.now()<end){const x=await fn();if(x)return x;await wait(step);}
 throw Error("Timeout: "+label);
}
async function cdp(url){
 const ws=new WebSocket(url), pending=new Map(), events=new Map();let id=0;
 await new Promise((ok,no)=>{const timeout=setTimeout(()=>no(Error("CDP did not open")),5000);
  ws.addEventListener("open",()=>{clearTimeout(timeout);ok();},{once:true});
  ws.addEventListener("error",()=>{clearTimeout(timeout);no(Error("CDP socket error"));},{once:true});
 });
 ws.addEventListener("message",e=>{const a=JSON.parse(String(e.data));
  if(a.id&&pending.has(a.id)){const [ok,no,t]=pending.get(a.id);pending.delete(a.id);clearTimeout(t);return a.error?no(Error(JSON.stringify(a.error))):ok(a.result);}
  for(const f of events.get(a.method)||[])f(a.params);
 });
 ws.addEventListener("close",()=>{for(const [,,t] of pending.values())clearTimeout(t);for(const [,no] of pending.values())no(Error("CDP closed"));pending.clear();});
 return {call(method,params={},timeout=15000){return new Promise((ok,no)=>{
  const key=++id,t=setTimeout(()=>{pending.delete(key);no(Error("Timeout: "+method))},timeout);pending.set(key,[ok,no,t]);
  ws.send(JSON.stringify({id:key,method,params}));
 });}, on(method,fn){if(!events.has(method))events.set(method,[]);events.get(method).push(fn);},close(){ws.close();}};
}
async function ev(ws,expression,awaitPromise=false,timeout=15000){
 const r=await ws.call("Runtime.evaluate",{expression,awaitPromise,returnByValue:true},timeout);
 if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);return r.result.value;
}
let processChrome,browser,debug,base,gpuDevices;
async function begin(){
 await new Promise(r=>server.listen(0,"127.0.0.1",r));base="http://127.0.0.1:"+server.address().port;
 const flags=[...(visible?["--new-window"]:["--headless=new"]),"--window-size="+width+","+height,"--force-device-scale-factor=1","--remote-debugging-port=0","--user-data-dir="+profile,
  "--no-first-run","--disable-default-apps","--disable-extensions","--disable-background-networking","--no-default-browser-check","--disable-background-timer-throttling","--disable-renderer-backgrounding","--mute-audio"];
 flags.push(...(soft?(backend==="webgpu"?["--enable-unsafe-webgpu","--enable-unsafe-swiftshader","--use-angle=swiftshader","--enable-features=Vulkan","--disable-vulkan-surface"]:["--enable-unsafe-swiftshader","--use-angle=swiftshader"]):["--enable-gpu","--disable-software-rasterizer"]));
 if(process.platform==="linux")flags.push("--no-sandbox","--disable-dev-shm-usage");
 processChrome=spawn(chrome,[...flags,"about:blank"],{windowsHide:true,stdio:"ignore"});let error;
 processChrome.on("error",e=>{error=e;});
 debug=await until(()=>{if(error)throw error;if(processChrome.exitCode!==null)throw Error("Chrome exited "+processChrome.exitCode);
  const f=P.join(profile,"DevToolsActivePort");if(!FS.existsSync(f))return null;
  const port=Number(FS.readFileSync(f,"utf8").split(/\r?\n/)[0]);return port?"http://127.0.0.1:"+port:null;
 },20000,"private Chromium debugger");
 const info=await(await fetch(debug+"/json/version")).json();browser=await cdp(info.webSocketDebuggerUrl);
 const system=await browser.call("SystemInfo.getInfo"); gpuDevices=system.gpu.devices;
 console.log(JSON.stringify({chrome:info.Browser,gpu:system.gpu.devices[0],server:base,revisions,manifestChecked,visible,backend}));
}
async function stage(variant,{wide=false,program=null,cam=null,firework=null,age=2.2,state=null,beat=4.35,vocal=null,director=false,production=false}={},run){
 const {targetId}=await browser.call("Target.createTarget",{url:"about:blank"});
 const tab=await until(async()=>(await(await fetch(debug+"/json/list")).json()).find(x=>x.id===targetId),10000,"test tab");
 const w=await cdp(tab.webSocketDebuggerUrl),errors=[],wristbandLogs=[];
 try {
  w.on("Runtime.exceptionThrown",e=>errors.push(e.exceptionDetails.exception?.description||e.exceptionDetails.text));
  w.on("Runtime.consoleAPICalled",e=>{const m=e.args.map(a=>a.description||a.value).join(" ");if(e.type==="error"&&/panicked|device lost|render pipeline|uncaught|validation error/i.test(m))errors.push(m);if(m.includes("Audience wristbands by sector"))wristbandLogs.push(m);});
  await w.call("Runtime.enable");await w.call("Page.enable");await w.call("Network.enable");
  await w.call("Network.setBlockedURLs",{urls:["http://127.0.0.1:5001/*","http://localhost:5001/*","ws://*","wss://*","https://*"]});
  await w.call("Page.addScriptToEvaluateOnNewDocument",{source:`localStorage.setItem('festivalHudHidden','1'); window.__festivalQAActualDevices=[]; if(typeof GPUAdapter!=='undefined'){const original=GPUAdapter.prototype.requestDevice; GPUAdapter.prototype.requestDevice=function(...args){const i=this.info;const rec={vendor:i?.vendor,architecture:i?.architecture,device:i?.device,description:i?.description,fallback:i?.isFallbackAdapter??this.isFallbackAdapter,resolved:false};window.__festivalQAActualDevices.push(rec);return original.apply(this,args).then(d=>{rec.resolved=true;return d;});};}`});
  await w.call("Page.addScriptToEvaluateOnNewDocument",{source:`(()=>{const remap=u=>typeof u==="string"&&u.startsWith("http://127.0.0.1:5001/")?u.replace(":5001/",":5002/"):u;const f=window.fetch.bind(window);window.fetch=(u,o)=>f(remap(u),o);const ES=window.EventSource;if(ES)window.EventSource=class extends ES{constructor(u,o){super(remap(u),o);}};})();`});
  await w.call("Emulation.setDeviceMetricsOverride",{width,height,deviceScaleFactor:1,mobile:false});
  const fixtureState=state??(program!==null||firework!==null?"drop":null);
  const qa=["1"];
  if(director)qa.push("director=1");
  if(fixtureState)qa.push("state="+fixtureState,"beat="+beat);
  if(program!==null)qa.push("program="+program);
  if(firework!==null)qa.push("firework="+firework,"firework-age="+age);
  if(vocal!==null)qa.push("vocal="+vocal);
  if(cam!==null||wide)qa.push("cam="+(cam??5));
  const url=base+"/"+variant+"/?backend="+backend+(production?"":"&qa="+qa.join(","));
  if(production)A(!fixtureState && program===null && cam===null && !wide && !director,"Production workload must not force QA parameters");
  if(visible)await w.call("Page.bringToFront");
  const nav=await w.call("Page.navigate",{url});A(!nav.errorText,nav.errorText);

  await until(()=>ev(w,"window.__festivalLastHud && document.getElementById('loading')===null",false,soft?60000:15000),180000,variant+" first HUD");
  const audit=await ev(w,"(async()=>{const c=document.querySelector('#bevy'),a=window.__festivalBackend==='webgpu'?await navigator.gpu?.requestAdapter({powerPreference:'high-performance'}):null,i=a?.info;return {backend:window.__festivalBackend,vendor:i?.vendor,architecture:i?.architecture,fallback:i?.isFallbackAdapter??a?.isFallbackAdapter,canvas:[c?.width,c?.height],wasm:performance.getEntriesByType('resource').find(x=>x.name.endsWith('_bg.wasm'))?.name,hudAdapter:window.__festivalLastHud?.adapter,actualDevices:window.__festivalQAActualDevices,qa:window.__festivalQa,crowd:window.__festivalCrowdMode,profile:window.__festivalProfile,flags:window.__festivalRenderFlags?.()}})()",true,soft?60000:15000);
  audit.wristbandLogs=wristbandLogs;
  A.equal(audit.backend,backend,JSON.stringify(audit));A.deepEqual(audit.canvas,[width,height]);
  A(audit.wasm?.includes(backend==="webgpu"?"show3d_webgpu_bg.wasm":"show3d_bg.wasm"));
  if(!soft){A.equal(audit.vendor,"nvidia");A.notEqual(audit.fallback,true);}
  if(production){
   A.equal(audit.qa,"","Production must not use qa=1");A.equal(audit.crowd,"","Production crowd must be full");
   A.equal(audit.profile?.scale,1);A.equal(audit.profile?.aa,"msaa");A.deepEqual(audit.profile?.isolate,[]);A.equal(audit.flags,"");
   if(strict){
    // Chrome on Windows may report Bevy's adapter as " Other" despite a
    // hardware WebGPU device. Observe successful *actual* device requests
    // before initialization, not the separate audit probe. Match single
    // NVIDIA GPU against independent CDP system identification.
    const expected=opt("expected-gpu","RTX 5060").toLowerCase();
    const nvidia=(gpuDevices||[]).filter(x=>x.vendorId===4318);
    const actual=(audit.actualDevices||[]).filter(d=>d.resolved);
    A(nvidia.length===1 && (nvidia[0].deviceString||"").toLowerCase().includes(expected),
       "CDP NVIDIA device not uniquely the expected GPU: "+JSON.stringify(gpuDevices));
    A(actual.length>=1 && actual.every(d=>d.vendor==="nvidia" && d.architecture==="blackwell" && d.fallback!==true),
       "Actual device requests did not resolve on NVIDIA Blackwell: "+JSON.stringify(audit));
    audit.hardwareEvidence={cdp:nvidia[0],actualDeviceRequests:actual};
   }
  }
  if(fixtureState) A.equal(await ev(w,"window.__festivalLastHud.state"),fixtureState.toUpperCase());
  await run(w,audit);
  A.deepEqual(errors,[],"Runtime errors in "+variant);
 }finally{w.close();await browser.call("Target.closeTarget",{targetId}).catch(()=>{});}
}


function armPage(seconds){
 const g={status:"waiting",reason:null,events:[],frames:[],hud:[],elapsed:0,watchdog:false};
 window.__festivalNativeGate=g;
 const button=document.createElement("button");
 button.textContent="Clique para iniciar a medição (30–60 s)";
 button.style.cssText="position:fixed;z-index:2147483647;top:18px;left:50%;transform:translateX(-50%);padding:12px 20px;background:#322264;color:white;border:1px solid #a6d6ff;border-radius:8px;font:600 16px system-ui;cursor:pointer";
 document.body.append(button);
 const visible=()=>document.visibilityState==="visible",focus=()=>document.hasFocus();
 const live=h=>h?.playing&&/^(virtualdj|virtualdj\+audio)$/i.test(h.source||"")&&h.audio_detail_live===true&&h.control_detail_live===true;
 let countdownAt=0,started=0,last=null,prev=null,terminal=false;
 function finish(status,reason){
  if(terminal)return;terminal=true;g.status=status;g.reason=reason||null;
  g.watchdog=document.body.innerText.includes("WebGPU parou");
  button.disabled=true;button.textContent=status==="complete"?"Medição concluída":"Medição interrompida";
 }
 function lifecycle(e){
  const sample=g.status==="sampling",v=visible(),f=focus();
  g.events.push({at:performance.now(),type:e.type,sample,visible:v,focus:f});
  if(sample&&(e.type==="blur"||!v||!f)){finish("interrupted","foco/visibilidade interrompidos");return;}
  if(g.status==="countdown"&&(!v||!f||e.type==="blur")){
   g.status="waiting";button.disabled=false;button.textContent="Clique para iniciar a medição";countdownAt=0;
  }
 }
 document.addEventListener("visibilitychange",lifecycle);window.addEventListener("blur",lifecycle);window.addEventListener("focus",lifecycle);
 button.addEventListener("click",e=>{
  if(!e.isTrusted||g.status!=="waiting")return;
  if(!visible()||!focus()||!live(window.__festivalLastHud)){button.textContent="Aguardando VirtualDJ + Bridge 0.17.1";return;}
  g.status="countdown";countdownAt=performance.now();button.disabled=true;button.textContent="Preparando…";
 });
 function tick(t){
  if(terminal)return;
  const h=window.__festivalLastHud;
  if(g.status==="countdown"&&t-countdownAt>=2000){
   if(!(visible()&&focus()&&live(h))){g.status="waiting";button.disabled=false;button.textContent="Clique para iniciar quando o áudio estiver conectado";}
   else{g.status="sampling";started=t;last=t;button.textContent="Medindo — mantenha esta janela na frente";g.events.push({at:t,type:"start",sample:true,visible:visible(),focus:focus()});}
  }else if(g.status==="sampling"){
   g.elapsed=t-started;
   if(!visible()||!focus()){finish("interrupted","foco/visibilidade interrompidos");return;}
   g.frames.push(t-last);last=t;
   if(h&&h!==prev){prev=h;g.hud.push({at:g.elapsed,source:h.source,state:h.state,playing:h.playing,audio:h.audio_detail_live,control:h.control_detail_live,frame_ms:h.frame_ms,camera:h.extra});}
   if(g.elapsed>=seconds*1000){finish("complete");return;}
  }
  requestAnimationFrame(tick);
 }
 requestAnimationFrame(tick);
}
async function clean(){
 if(browser){await browser.call("Browser.close",{},3000).catch(()=>{});browser.close();}
 server.closeAllConnections?.();server.close();
 if(processChrome&&processChrome.exitCode===null){await wait(400);if(processChrome.exitCode===null)processChrome.kill();await wait(200);}
 try {
  const real=FS.realpathSync(profile);
  if(inside(tmp,real)&&P.dirname(real)===tmp&&P.basename(real).startsWith(prefix))FS.rmSync(real,{recursive:true,force:true});
 }catch(e){if(e.code!=="ENOENT")console.error("Profile cleanup:",e.message);}
}
(async()=>{
 try{
  // Only the isolated candidate Bridge; no commands, recording or track metadata.
  const health=await(await fetch("http://127.0.0.1:5002/health",{signal:AbortSignal.timeout(5000)})).json();
  A(health.ok&&health.bridge_version==="0.17.1"&&health.vdj_connected,"Expected live candidate Bridge 0.17.1 on isolated port 5002");
  await begin();
  await stage("new",{production:true},async(w,audit)=>{
    await ev(w,"("+armPage.toString()+")("+seconds+")",false,15000);
    // A host-side deadline continues even when Chromium suspends callbacks.
    const stop=Date.now()+(armWait+seconds+12)*1000;
    let raw=null,sampleDeadline=null;
    while(Date.now()<stop){
      let p;
      try{p=await ev(w,"(()=>{const g=window.__festivalNativeGate;return g&&{status:g.status,elapsed:g.elapsed};})()",false,3000);}catch{break;}
      if(p?.status==="sampling"&&sampleDeadline===null)sampleDeadline=Date.now()+seconds*1000+2500;
      if(p&&["complete","interrupted"].includes(p.status)){
       try{raw=await ev(w,"window.__festivalNativeGate",false,5000);}catch{}break;
      }
      if(sampleDeadline!==null&&Date.now()>sampleDeadline)break;
      await wait(650);
    }
    if(!raw){
     try{raw=await ev(w,"window.__festivalNativeGate",false,2000);}catch{}
     raw={...(raw||{}),status:"deadline",reason:"host deadline or renderer unresponsive"};
    }
    const stats=assessLive(raw,seconds);
    FS.writeFileSync(P.join(out,"live-foreground-gate.json"),JSON.stringify({stats,audit,revisions,manifestChecked,seconds,raw},null,2));
    console.log(JSON.stringify({stats,audit,revisions,manifestChecked}));
    if(stats.status!=="pass")process.exitCode=2;
    // Finish indication briefly remains visible. Never refocus.
    await wait(1800);
  });
 }finally{await clean();}
})().catch(e=>{console.error(e.stack||String(e));process.exitCode=1;});
