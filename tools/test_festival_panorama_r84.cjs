// LED framing acceptance in isolated Chromium, Node 22+. Usage: node this.cjs NEW [STOCK] [--mode=all|fit|fit-all|sky|crowd|crowd-contrast|wristbands|dj|dj-control|beam|director|seek-camera|perf|prod-perf|prod-smoke|prod-soak] [--strict] [--visible] [--expected-new=SHA --expected-stock=SHA --manifest=FILE] [--seconds=20] [--out=DIR]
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
function prodGate(s) {
 const bad=[], f=s.raf, h=s.engine;
 if(f.fps<58)bad.push("rAF FPS below 58");
 if(f.p95===null||f.p95>20)bad.push("rAF p95 above 20 ms");
 if(f.over50>Math.max(1,Math.floor(f.ms/20000)))bad.push("too many >50 ms frames");
 if(h.frames<Math.max(10,Math.floor(f.ms/1000*8)))bad.push("insufficient distinct engine HUD samples");
 if(h.fps<55||h.p95===null||h.p95>22)bad.push("engine frame rate/p95 below gate");
 if(["groove","build","drop","high","breakdown"].some(k=>!s.phases?.[k]))bad.push("missing phase statistics");
 for(const [label,v] of Object.entries(s.phases||{})){
  if(v.frames<60||v.fps<58||v.p95===null||v.p95>20)bad.push("phase "+label+" failed");
 }
 if(!s.confirmedDrop)bad.push("confirmed drop never observed");
 if(["GROOVE","BUILDUP","DROP","HIGH_ENERGY","BREAKDOWN"].some(x=>!s.states.includes(x)))bad.push("missing workload state");
 return bad;
}
if(argv.includes("--self-test")){
 const x=Array(1200).fill(1000/60),h=Array(400).fill(1000/60);
 const good={raf:frameStats(x),engine:frameStats(h),phases:Object.fromEntries(["groove","build","drop","high","breakdown"].map(k=>[k,frameStats(x.slice(0,240))])),
  confirmedDrop:true,states:["GROOVE","BUILDUP","DROP","HIGH_ENERGY","BREAKDOWN"]};
 A.deepEqual(prodGate(good),[]);
 A(prodGate({...good,engine:frameStats(Array(400).fill(31))}).some(x=>x.includes("engine")));
 A(prodGate({...good,raf:frameStats(Array(600).fill(33))}).some(x=>x.includes("rAF FPS")));
 A(prodGate({...good,phases:{...good.phases,drop:frameStats(Array(100).fill(25))}}).some(x=>x.includes("phase drop")));
 A(prodGate({...good,confirmedDrop:false}).includes("confirmed drop never observed"));
 A(prodGate({...good,engine:frameStats([])}).some(x=>x.includes("insufficient")));
 console.log("PASS production performance gate self-test (6 cases)");process.exit(0);
}
const roots=argv.filter(s=>!s.startsWith("--")).map(p=>FS.realpathSync(P.resolve(p)));
A(roots.length>0&&roots.length<=2,"Specify candidate directory and optional baseline directory");
const mode=opt("mode","all"),seconds=Number(opt("seconds","20")),out=P.resolve(opt("out","festival-signal-qa"));
A(["all","fit","fit-all","sky","crowd","crowd-contrast","wristbands","dj","dj-control","beam","director","seek-camera","perf","prod-perf","prod-smoke","prod-soak","micro-led-visual","micro-tower-visual","festival-panorama"].includes(mode));A(seconds>=10&&seconds<=90);
const soft=argv.includes("--software"), strict=argv.includes("--strict"),visible=argv.includes("--visible");
const backend=opt("backend","webgpu");
A(["webgpu","webgl2"].includes(backend) && (backend==="webgpu"||soft&&!strict),"WebGL2 allowed only in software diagnostics");
const width=Number(opt("width","1920")),height=Math.round(width*9/16);
A(Number.isInteger(width)&&width>=640&&width<=3840);
A(!strict||(!soft&&width===1920&&backend==="webgpu"&&mode==="prod-perf"&&roots.length===2),
 "Strict gate requires prod-perf, exact baseline + candidate, native 1080p hardware WebGPU. QA modes disable MSAA and reduce crowd.");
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
let processChrome,browser,debug,base;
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
 const system=await browser.call("SystemInfo.getInfo");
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
  await w.call("Page.addScriptToEvaluateOnNewDocument",{source:"localStorage.setItem('festivalHudHidden','1');"});
  await w.call("Emulation.setDeviceMetricsOverride",{width,height,deviceScaleFactor:1,mobile:false});
  const fixtureState=state??(firework!==null?"drop":null);
  const qa=["1"];
  if(mode==="micro-tower-visual")qa.push("lights=1");
  if(director)qa.push("director=1");
  if(fixtureState)qa.push("state="+fixtureState,"beat="+beat);
  if(program!==null)qa.push("program="+program);
  if(firework!==null)qa.push("firework="+firework,"firework-age="+age);
  if(vocal!==null)qa.push("vocal="+vocal);
  if(cam!==null||wide)qa.push("cam="+(cam??5));
  const url=base+"/"+variant+"/?backend="+backend+(production?"":"&qa="+qa.join(","));
  if(production)A(!fixtureState && program===null && cam===null && !wide && !director,"Production workload must not force QA parameters");
  const nav=await w.call("Page.navigate",{url});A(!nav.errorText,nav.errorText);
  await until(()=>ev(w,"window.__festivalLastHud && document.getElementById('loading')===null",false,soft?60000:15000),180000,variant+" first HUD");
  const audit=await ev(w,"(async()=>{const c=document.querySelector('#bevy'),a=window.__festivalBackend==='webgpu'?await navigator.gpu?.requestAdapter({powerPreference:'high-performance'}):null,i=a?.info;return {backend:window.__festivalBackend,vendor:i?.vendor,architecture:i?.architecture,fallback:i?.isFallbackAdapter??a?.isFallbackAdapter,canvas:[c?.width,c?.height],wasm:performance.getEntriesByType('resource').find(x=>x.name.endsWith('_bg.wasm'))?.name,hudAdapter:window.__festivalLastHud?.adapter,qa:window.__festivalQa,crowd:window.__festivalCrowdMode,profile:window.__festivalProfile,flags:window.__festivalRenderFlags?.()}})()",true,soft?60000:15000);
  audit.wristbandLogs=wristbandLogs;
  A.equal(audit.backend,backend,JSON.stringify(audit));A.deepEqual(audit.canvas,[width,height]);
  A(audit.wasm?.includes(backend==="webgpu"?"show3d_webgpu_bg.wasm":"show3d_bg.wasm"));
  if(!soft){A.equal(audit.vendor,"nvidia");A.notEqual(audit.fallback,true);}
  if(production){
   A.equal(audit.qa,"","Production must not use qa=1");A.equal(audit.crowd,"","Production crowd must be full");
   A.equal(audit.profile?.scale,1);A.equal(audit.profile?.aa,"msaa");A.deepEqual(audit.profile?.isolate,[]);A.equal(audit.flags,"");
   if(strict)A(/NVIDIA|GeForce/i.test(audit.hudAdapter||"") && (audit.hudAdapter||"").toLowerCase().includes(opt("expected-gpu","RTX 5060").toLowerCase()),
      "The actual Bevy adapter (not just a secondary WebGPU probe) must be the expected GPU: "+JSON.stringify(audit));
  }
  if(fixtureState) A.equal(await ev(w,"window.__festivalLastHud.state"),fixtureState.toUpperCase());
  await run(w,audit);
  A.deepEqual(errors,[],"Runtime errors in "+variant);
 }finally{w.close();await browser.call("Target.closeTarget",{targetId}).catch(()=>{});}
}


function inject(stepClock=false) {
 const start=performance.now();
 const bpm=128;
 let origin=4, stepBeat=4, stamp=0, activeId=0, events={}, count=0, last=0, micro=[];
 window.__signalInput={label:"search",state:"BREAKDOWN",id:0};
 function publish(){
  const now=performance.now(), ms=(now-start), input=window.__signalInput;
  const beat=stepClock?stepBeat:origin+ms*bpm/60000, phase=beat%1;
  if(input.id && input.id!==activeId){
   activeId=input.id;stamp=Date.now()/1000-(input.stale?2:0);
   events[activeId]={seq:activeId,type:"drop_impact",beat:Math.floor(beat),timestamp:stamp};
  }
  if(input.accents){
   const elapsed=now-last, gap=Number.isFinite(input.gap)?Math.max(43,input.gap):Math.max(43,146-20*(now-(input.start||now))/1000);
   if(elapsed>=gap){last=now;micro.push({seq:++count,band:Number.isInteger(input.band)&&input.band>=0&&input.band<=2?input.band:count%2+1,strength:.86,at:now,gap_ms:gap});}
  }else{micro=[];}
  micro=micro.filter(p=>now-p.at<=130).slice(-5);
  const silence=input.silence===true, hard=input.hard===true;
  const forecast=Number.isFinite(input.target)?Math.max(0,input.target-beat):null;
  const packet={
   timestamp:Date.now()/1000,protocol_version:3,signal_quality:input.quality??"LIVE",source:input.controlMode?"virtualdj":"VirtualDJ",bridge_version:input.controlMode?"0.17.1":"0.16.0",
   ...(input.controlMode?{deck:1,control_detail:input.control?{deck:1,sample_age_ms:15,...input.control}:null}:{}),
   bpm,beat_phase:phase,beat_number:Math.floor(beat),playing:!input.paused,silence,silence_stage:silence?2:0,
   musical_state:input.state, drop_detected:input.state==="DROP",drop_armed:forecast!==null,
   state_reason:input.reason||"fixture",drop_source:hard?"audio":undefined,
   last_transition: input.id ? {from:"BUILDUP",to:"DROP",reason:input.reason||"impacto multi-sinal",beat: Math.floor(beat)}:null,
   beats_to_drop:forecast,next_drop_beat:forecast===null?null:input.target,
   low_energy: hard ? .72 : .12, mid_energy:.38,high_energy:.53,overall_energy:hard?.78:.50,
   festival_energy:input.energy??(input.state==="DROP" ? 91 : input.state==="BUILDUP" ? 70 : 39),
   event_seq:activeId,events:input.id&&events[input.id]?[events[input.id]]:[],
   instruments:{kick:hard && phase<.16 ? .91 : .09, bass:hard?.71:.08,snare:0,hat:0,vocal:input.state==="BREAKDOWN"?.66:0},
   audio_detail:input.audioNull?null:{bands:[.17,.19,.24,.44,.46,.63,.58,.51],wave:Array(16).fill(.22),transients:Array(8).fill(input.attack??0),level:input.level??.2,
    silence,sample_age_ms:input.audioAge??6,micro:input.fixedMicro??micro.map(x=>({seq:x.seq,band:x.band,strength:x.strength,age_ms:now-x.at,gap_ms:x.gap_ms}))}
  };
  window.__signalBeat=beat;
  window.__festivalMusicJson=JSON.stringify(packet);
  window.__festivalMusicSeq++;
 }
 window.setTestScene = obj=>{
  if(Number.isFinite(obj.seek)){
   // Deliberate phase discontinuity as well as beat index jump, so
   // the renderer's real Bridge clock must reanchor.
   const target=Math.floor(obj.seek)+((window.__signalBeat%1+.47)%1);
   origin=target-(performance.now()-start)*bpm/60000;if(stepClock)stepBeat=target;
  }
  window.__signalInput={...obj,start:performance.now(),target:Number.isFinite(obj.forecast)?window.__signalBeat+obj.forecast:null};
  if(!stepClock)publish(); return window.__signalInput;
 };
 if(stepClock){
  // Slow software rasterizers may take >4s/frame; real Bridge cue
  // expiry is 2s and director resync rejects large clock jumps. For a
  // *functional* software test only, emit a new simulated packet on
  // each actual WASM consumer read. This makes each event fresh when
  // it exists, not a replay of an old event. Do not use for FPS/latency.
  const originalRead=window.__readFestivalSeq;
  window.__readFestivalSeq=()=>{stepBeat+=.75;publish();return originalRead();};
 }else window.__signalTimer=setInterval(publish,1000/30);
 publish();
}
function snapshot(w,name){
 return w.call("Page.captureScreenshot",{format:"jpeg",quality:92,fromSurface:true,captureBeyondViewport:false},soft?150000:15000).then(r=>{
  const bytes=Buffer.from(r.data,"base64");
  FS.writeFileSync(P.join(out,name+".jpg"),bytes);
  return C.createHash("sha256").update(bytes).digest("hex");
 });
}
const scene=async(w,label,state,extras={})=>ev(w,"setTestScene("+JSON.stringify({label,state,...extras})+")");
const has=(w,expr,label)=>until(()=>ev(w,expr),12000,label,45);
async function keyF(w){
 await w.call("Input.dispatchKeyEvent",{type:"keyDown",key:"f",code:"KeyF",windowsVirtualKeyCode:70});
 await wait(35);
 await w.call("Input.dispatchKeyEvent",{type:"keyUp",key:"f",code:"KeyF",windowsVirtualKeyCode:70});
}
async function perf(w,audit,fpv,label){
 await ev(w,"("+inject+")()");
 await scene(w,"warmup","BUILDUP",{forecast:7,accents:true});
 await wait(1650);
 if(fpv){
  await keyF(w);
  await until(()=>ev(w,"/voo FPV/i.test(window.__festivalLastHud?.extra||'')"),6500,"confirmed FPV HUD");
 }
 const duration=seconds*1000;
 const sample=await ev(w,"(async(duration)=>{const out=[],cameras=new Set(),t0=performance.now();let last,drop=false,echo=false;return new Promise(resolve=>{function f(t){if(last!==undefined)out.push(t-last);last=t;const age=t-t0;if(!drop&&age>=4000){drop=true;setTestScene({label:'perf-drop',state:'DROP',id:101,hard:true});}if(!echo&&age>duration-2500){echo=true;setTestScene({label:'perf-echo',state:'HIGH_ENERGY',hard:true});}cameras.add(window.__festivalLastHud?.extra||'');if(age<duration)requestAnimationFrame(f);else resolve({out,cameras:[...cameras]});}requestAnimationFrame(f);});})("+duration+")",true,duration+10000);
 const frames=sample.out,sum=frames.reduce((a,b)=>a+b,0),sorted=frames.slice().sort((a,b)=>a-b);
 A(frames.length>0,"No rAF records");
 const stats={label,canvas:audit.canvas,backend:audit.backend,adapter:audit.vendor,architecture:audit.architecture,ms:sum,frames:frames.length,fps:1000*frames.length/sum,p95:sorted[Math.floor(sorted.length*.95)],over50:frames.filter(x=>x>50.1).length,cameras:sample.cameras};
 FS.writeFileSync(P.join(out,label+".json"),JSON.stringify({stats,frameMs:frames},null,2));
 console.log(JSON.stringify(stats));
 return stats;
}
async function key(w,letter){
 const code="Key"+letter.toUpperCase(),n=letter.toUpperCase().charCodeAt(0);
 await w.call("Input.dispatchKeyEvent",{type:"keyDown",key:letter,code,windowsVirtualKeyCode:n});
 await wait(45);
 await w.call("Input.dispatchKeyEvent",{type:"keyUp",key:letter,code,windowsVirtualKeyCode:n});
}
async function manualShot(w,name){
 let extra=await ev(w,"window.__festivalLastHud?.extra||''");
 if(!/câmera manual:/i.test(extra)){
  await key(w,"c");await has(w,"/câmera manual:/i.test(window.__festivalLastHud?.extra||'')","production manual camera");
 }
 if(name==="voo FPV pela plateia"){
  await key(w,"f");await has(w,"/voo FPV/i.test(window.__festivalLastHud?.extra||'')","production FPV");
  return;
 }
 for(let i=0;i<21;i++){
  extra=await ev(w,"window.__festivalLastHud?.extra||''");
  if(extra.includes(name)){await wait(1200);return;}
  await key(w,"v");
  await until(()=>ev(w,"window.__festivalLastHud?.extra!=="+JSON.stringify(extra)),8000,"advance real camera",60);
 }
 throw Error("Production camera not found: "+name);
}
function sampleProduction(duration){
 const control={filter_active:true,filter_position:.86,loop_active:true,loop_beats:.25,effects_active:true,mix_overlap:.53};
 const common={controlMode:true,quality:"vdj+audio",control,hard:true,accents:true,level:.65};
 const plan=[
  [0,"groove","GROOVE",{...common,energy:68,band:2,gap:74}],
  [.20,"build","BUILDUP",{...common,energy:82,band:1,gap:43,forecast:duration*.20*128/60000}],
  [.40,"drop","DROP",{...common,energy:94,id:101,band:0,gap:83}],
  [.70,"high","HIGH_ENERGY",{...common,energy:86,band:2,gap:47}],
  [.88,"breakdown","BREAKDOWN",{...common,hard:false,energy:28,accents:false,level:.18}]
 ];
 const frames=[],engine=[],phaseFrames={},states=new Set(),cameras=new Set();
 let last,prevHud,index=0,maxDrops=0,t0;
 const initialDrops=window.__festivalLastHud?.drops||0;
 function apply(i){
  const [,label,state,data]=plan[i];
  setTestScene({label:"prod-"+label,state,...data});
  phaseFrames[label]=phaseFrames[label]||[];
 }
 return new Promise(resolve=>{
  function f(t){
   if(t0===undefined){t0=t;apply(0);}
   if(last!==undefined){const ms=t-last;frames.push(ms);phaseFrames[plan[index][1]].push(ms);}
   last=t;
   const age=t-t0;
   while(index+1<plan.length && age>=plan[index+1][0]*duration){index++;apply(index);}
   const h=window.__festivalLastHud;
   if(h && h!==prevHud){
    prevHud=h;if(Number.isFinite(h.frame_ms)&&h.frame_ms>0)engine.push(h.frame_ms);
    if(h.state)states.add(h.state);if(h.extra)cameras.add(h.extra);
    maxDrops=Math.max(maxDrops,h.drops||0);
   }
   if(age<duration)requestAnimationFrame(f);
   else resolve({frames,engine,phaseFrames,states:[...states],cameras:[...cameras],initialDrops,maxDrops});
  }
  requestAnimationFrame(f);
 });
}
async function prodPerf(w,audit,kind,label){
 await ev(w,"("+inject+")()");
 await scene(w,"prod-warmup","GROOVE",{controlMode:true,quality:"vdj+audio",energy:68,hard:true,accents:true});
 await has(w,"window.__festivalLastHud?.state==='GROOVE' && window.__festivalLastHud?.audio_detail_live===true","production synthetic data");
 if(kind==="wide")await manualShot(w,"aérea ampla");
 if(kind==="close")await manualShot(w,"close da cabine");
 if(kind==="fpv")await manualShot(w,"voo FPV pela plateia");
 await wait(kind==="fpv"?300:1600);
 const duration=(kind==="fpv"?Math.min(seconds,22):seconds)*1000;
 const result=await ev(w,"("+sampleProduction.toString()+")("+duration+")",true,duration+15000);
 const stats={label,kind,audit,raf:frameStats(result.frames),engine:frameStats(result.engine),
   phases:Object.fromEntries(Object.entries(result.phaseFrames).map(([k,v])=>[k,frameStats(v)])),
   cameras:result.cameras,states:result.states,confirmedDrop:result.maxDrops>result.initialDrops};
 stats.gate=prodGate(stats);
 FS.writeFileSync(P.join(out,label+".json"),JSON.stringify({stats,result,revisions},null,2));
 console.log(JSON.stringify(stats));
 await snapshot(w,label+"-final");
 return stats;
}
function verifyCaptureDiversity(kind,hashes){
 const unique=new Set(hashes).size;
 console.log(JSON.stringify({visualCheck:kind,captures:hashes.length,unique,
    status:unique===hashes.length?"distinct-captures":soft?"inconclusive-software":"capture-mismatch"}));
 if(!soft)A.equal(unique,hashes.length,"Distinct fixture screenshots must not repeat: "+kind);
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
  await begin();
  if(mode==="prod-smoke"){
   await stage("new",{production:true},async(w,audit)=>{
    // No FPS claim: this proves the full-quality routing and real
    // synthetic-packet entry point, even in a slow software browser.
    await ev(w,"("+inject+")()");
    await scene(w,"prod-smoke","GROOVE",{controlMode:true,quality:"vdj+audio",hard:true,energy:68,accents:true});
    await until(()=>ev(w,"window.__festivalLastHud?.source==='virtualdj' && window.__festivalLastHud?.state==='GROOVE'",false,60000),120000,"production smoke synthetic telemetry",200);
    const evidence={audit,hash:null,hud:await ev(w,"window.__festivalLastHud",false,60000),revisions,manifestChecked};
    // Even if a very slow CPU rasterizer stalls a screenshot, retain
    // the full route and HUD evidence rather than losing the whole log.
    FS.writeFileSync(P.join(out,"production-smoke.json"),JSON.stringify(evidence,null,2));
    const hash=await snapshot(w,"production-smoke");
    evidence.hash=hash;
    FS.writeFileSync(P.join(out,"production-smoke.json"),JSON.stringify(evidence,null,2));
    console.log(JSON.stringify({pass:"production-smoke",audit,hash,revisions}));
   });
  }
  if(mode==="prod-soak"){
   // Exact production route, no QA shortcuts; unique impact each cycle.
   // Software is only a stability diagnostic, not a throughput benchmark.
   A(expectedNew && manifestPath,"soak requires revision-verified artifact");
   const stepClock=argv.includes("--step-clock"), collectGc=argv.includes("--collect-gc");
   A(!collectGc||soft,"GC diagnostic only in software QA");
   A(!stepClock||soft,"step clock is software functional QA only");
   A(soft||(visible&&width===1920&&backend==="webgpu"),"real-time hardware soak requires visible native 1080p WebGPU");
   await stage("new",{production:true},async(w,audit)=>{
    if(!soft)A(/RTX 5060/i.test(audit.hudAdapter||""),"real-time soak requires RTX 5060");
    await ev(w,"("+inject+")("+stepClock+")");
    const states=[], memory=[], cycles=3;
    const baseSignal={controlMode:true,quality:"vdj+audio",hard:true,accents:true,
      control:{filter_active:true,filter_position:.86,loop_active:true,loop_beats:.25,effects_active:true,mix_overlap:.53}};
    const hudState=()=>ev(w,"window.__festivalLastHud",false,60000);
    const waitState=async(state,dropExpected,label)=>{
     return until(async()=>{
      const h=await hudState();
      return h?.state===state && h.source==="virtualdj" &&
        h.audio_detail_live===true && h.drops===dropExpected ? h : null;
     },120000,label,150);
    };
    const setPhase=async(label,state,ex,dropExpected)=>{
     await ev(w,"setTestScene("+JSON.stringify({label,state,...baseSignal,...ex})+")",false,60000);
     let h;
     try{h=await waitState(state,dropExpected,label);}
     catch(e){
      const last=await hudState().catch(()=>null);
      const input=await ev(w,"({beat:window.__signalBeat,input:window.__signalInput})",false,60000).catch(()=>null);
      FS.writeFileSync(P.join(out,"soak-failure.json"),JSON.stringify({label,state,dropExpected,last,input,states,memory},null,2));
      throw e;
     }
     states.push({label,state:h.state,drops:h.drops,dropBeat:h.drop_beat,fixtureBeat:await ev(w,"window.__signalBeat",false,60000),camera:h.extra,
       audio:h.audio_detail_live,control:h.control_detail_live});
     // Unique HUD heartbeat after transition: not just a cached sample.
     await ev(w,"window.__soakPrevHud=window.__festivalLastHud",false,60000);
     await until(()=>ev(w,"window.__festivalLastHud!==window.__soakPrevHud",false,60000),90000,label+" next frame",200);
     const end=await hudState();A.equal(end.drops,dropExpected,label+" repeated/false drop");A.equal(end.state,state);
     FS.writeFileSync(P.join(out,"soak-progress.json"),JSON.stringify({audit,states,memory,revisions,manifestChecked},null,2));
    };
    const inspect=async(label)=>{
     const heap=await w.call("Runtime.getHeapUsage",{},60000);
     const dom=await w.call("Memory.getDOMCounters",{},60000);
     const entry={label,heap,dom};
     if(collectGc){
      // Only diagnostic: renderer can retain uncollected wrappers in the
      // DOM counter. Compare before vs two explicit full collections.
      await w.call("HeapProfiler.enable",{},60000);
      await w.call("HeapProfiler.collectGarbage",{},60000);
      await w.call("HeapProfiler.collectGarbage",{},60000);
      entry.postGc={heap:await w.call("Runtime.getHeapUsage",{},60000),dom:await w.call("Memory.getDOMCounters",{},60000)};
     }
     memory.push(entry);
    };
    await ev(w,"setTestScene("+JSON.stringify({label:"warmup",state:"GROOVE",...baseSignal,energy:68})+")",false,60000);
    await until(()=>ev(w,"window.__festivalLastHud?.state==='GROOVE' && window.__festivalLastHud?.source==='virtualdj'",false,60000),120000,"initial musical state");
    let drops=(await hudState()).drops;
    await inspect("warmup");
    for(let i=1;i<=cycles;i++){
     await setPhase(i+"-groove","GROOVE",{energy:68,band:2,gap:74},drops);
     await setPhase(i+"-false-forecast","BUILDUP",{energy:82,forecast:6,gap:43,band:1},drops);
     await setPhase(i+"-confirmed","DROP",{energy:94,id:600+i,band:0,gap:83},++drops);
     await setPhase(i+"-high","HIGH_ENERGY",{energy:85,band:2,gap:47},drops);
     await setPhase(i+"-breakdown","BREAKDOWN",{energy:28,hard:false,accents:false,level:.18,control:null},drops);
     await inspect("cycle-"+i);
     // Both the music edge and director intentionally debounce for four
     // musical beats. The accelerated CPU fixture can finish five phases
     // before that window expires. Give each new impact a separate phrase.
     const beat=await ev(w,"window.__signalBeat",false,60000);
     await until(()=>ev(w,"window.__signalBeat >= "+((beat+(stepClock?8:16))),false,60000),
       150000,"separate musical phrase "+i,200);
     const after=await hudState();A.equal(after.drops,drops,"breakdown dwell invented a drop");
    }
    const result={audit,cycles,states,memory,revisions,manifestChecked,stepClock,
        pass:"production-soak",collectGc,notes:stepClock?"Software functional step-clock scene integrity; not real-time audio, FPS or leak guarantee.":"Real-time synthetic musical cycles; heap/DOM diagnostic, not live VirtualDJ or GPU-memory leak guarantee."};
    FS.writeFileSync(P.join(out,"soak-result.json"),JSON.stringify(result,null,2));
    console.log(JSON.stringify(result));
   });
  }
  if(mode==="prod-perf"){
   const all=[],failures=[];
   for(const kind of ["wide","fpv","close","director"]){
    let baseline=null;
    if(roots[1] && (kind==="wide"||kind==="fpv"))await stage("stock",{production:true},async(w,a)=>{baseline=await prodPerf(w,a,kind,"stock-"+kind);all.push(baseline);});
    let stats;
    await stage("new",{production:true},async(w,a)=>{stats=await prodPerf(w,a,kind,"candidate-"+kind);all.push(stats);});
    if(strict&&stats.gate.length)failures.push({kind,gate:stats.gate});
    if(baseline){
     const ratio=stats.raf.fps/baseline.raf.fps;
     const comparison={kind,ratio,fpsDelta:stats.raf.fps-baseline.raf.fps,p95Delta:stats.raf.p95-baseline.raf.p95};
     console.log(JSON.stringify({productionComparison:comparison}));
     if(strict&&ratio<.97)failures.push({kind,comparison});
    }
   }
   FS.writeFileSync(P.join(out,"production-acceptance.json"),JSON.stringify({revisions,manifestChecked,visible,strict,all,failures},null,2));
   if(strict)A.deepEqual(failures,[],"Production performance and comparative gate failed");
  }
  if(mode==="all"||mode==="fit"||mode==="fit-all") {
   const hashes=[];
   const programs=mode==="fit-all"?Array.from({length:31},(_,i)=>i):[9,12,19,20,22,23,24,25,26,27,28,29,30];
   for(const program of programs) {
    await stage("new",{wide:true,program},async(w,audit)=>{
     hashes.push(await snapshot(w,"led-"+program.toString().padStart(2,"0")));
     console.log(JSON.stringify({pass:"fit",program,audit}));
    });
   }
   verifyCaptureDiversity("fit",hashes);
  }
  if(mode==="sky"){
   const hashes=[],evidence=[];
   const cam=Number(opt("sky-cam","12"));
   for(const [firework,age] of [["peony",1.4],["peony",1.7],["peony",2.2],["peony",3.4],["comet",1.2]]){
    await stage("new",{cam,firework,age},async(w,audit)=>{
     const hash=await snapshot(w,"firework-"+firework+"-"+age);hashes.push(hash);
     evidence.push({firework,age,cam,hash,audit});
    });
   }
   verifyCaptureDiversity("sky",hashes);
   FS.writeFileSync(P.join(out,"firework-visibility.json"),JSON.stringify(evidence,null,2));
  }
  if(mode==="all"||mode==="crowd"){
   const hashes=[];
   for(const vocal of [0.0,0.95]){
    await stage("new",{cam:5,state:"breakdown",beat:100.15,vocal},async(w,audit)=>{
     await wait(1500);
     hashes.push(await snapshot(w,"crowd-vocal-"+vocal));console.log(JSON.stringify({pass:"crowd-capture",vocal,audit}));
    });
   }
   verifyCaptureDiversity("crowd",hashes);
  }
  if(mode==="festival-panorama"){
   const traces=[];
   // Two existing musical moods on the contemplative aerial, and a
   // frontal control angle untouched by the source change.
   for(const [cam,state,beat,vocal,name] of [[11,"breakdown",100.15,.95,"panorama-breakdown"],[11,"groove",64.15,0,"panorama-groove"],[0,"breakdown",100.15,.95,"control-frontal"]]){
    await stage("new",{cam,state,beat,vocal,program:28},async(w,audit)=>{
     await wait(1800);
     const h=await ev(w,"window.__festivalLastHud",false,soft?60000:15000);
     A.equal(h.state,state.toUpperCase());
     A(h.extra?.includes(cam===11?"aéreo contemplativo":"frontal monumental"),"Expected pinned shot: "+JSON.stringify(h));
     A.equal(h.drops,0,"No confirmed drop in quiet fixture");
     traces.push({name,cam,state,hud:h.extra,drops:h.drops,hash:await snapshot(w,name),audit});
    });
   }
   A.equal(traces.length,3);
   FS.writeFileSync(P.join(out,"panorama.json"),JSON.stringify({traces,notes:"Paired fixed state render fixtures; no live audio, latency or native FPS claim."},null,2));
  }
  if(mode==="crowd-contrast") {
   // Paired wide and low camera fixtures. Compare the actual audience
   // silhouettes, depth, and stage visibility; not only whole-frame hashes.
   for(const variant of (roots[1]?["stock","new"]:["new"])){
    for(const cam of [5,7]) for(const state of ["breakdown","drop"]){
     await stage(variant,{cam,state,beat:100.15,vocal:state==="breakdown"?0.95:0},async(w,audit)=>{
      await wait(1500);
      const name="crowd-contrast-"+variant+"-"+cam+"-"+state;
      const hash=await snapshot(w,name);
      console.log(JSON.stringify({pass:"crowd-contrast",variant,cam,state,hash,audit}));
     });
    }
   }
  }
  if(mode==="wristbands"){
   // Existing renderer/camera and synthetic Bridge. No VDJ or hardware
   // capture permission. A real Director confirmation, not a forced DROP.
   for(const cam of [0,5,7]){
    await stage("new",{cam,director:true},async(w,audit)=>{
     await ev(w,"("+inject+")()");
     const captures=[],hashes=[];
     const photo=async label=>{
      const hash=await snapshot(w,"wristbands-"+cam+"-"+label);
      const direction=await ev(w,"window.__festivalShowDirection");
      hashes.push(hash);captures.push({label,hash,direction});
     };
     await scene(w,"wrist-breakdown","BREAKDOWN",{});
     await has(w,"window.__festivalLastHud?.state==='BREAKDOWN'","breakdown state");
     await wait(1500);await photo("breakdown");
     await scene(w,"wrist-high","HIGH_ENERGY",{hard:true});
     await wait(900);await photo("orbit-1");
     await wait(1200);await photo("orbit-2");
     await scene(w,"wrist-build","BUILDUP",{forecast:5,accents:true});
     await wait(1500);await photo("build");
     const before=await ev(w,"window.__festivalShowDirection?.dropCount||0");
     await scene(w,"wrist-confirmed","DROP",{id:101,hard:true});
     await has(w,"(window.__festivalShowDirection?.dropCount||0)>"+before,"confirmed wristband impact");
     await wait(180);await photo("drop-front-crest");
     await wait(500);await photo("drop-rear-crest");
     await scene(w,"wrist-quiet","BREAKDOWN",{silence:true});
     await wait(650);await photo("quiet");
     FS.writeFileSync(P.join(out,"wristbands-"+cam+".json"),JSON.stringify({cam,captures,audit},null,2));
     verifyCaptureDiversity("wristbands-"+cam,hashes);
    });
   }
  }
  if(mode==="all"||mode==="beam"){
   // Live synthetic spectral packets, not a fixed-beat QA state (which
   // intentionally clears optional audio_detail). Inspect the three physical
   // rows and their lens/spot colours, not just image hash diversity.
   await stage("new",{cam:5},async(w,audit)=>{
    await ev(w,"("+inject+")()");
    const hashes=[];
    for(const band of [0,1,2]){
     await scene(w,"beam-spectrum-"+band,"GROOVE",{accents:true,band,gap:43,level:.55});
     await has(w,"window.__festivalLastHud?.audio_detail_live===true","live master spectrum");
     await wait(400);
     hashes.push(await snapshot(w,"beam-spectrum-"+band));
     console.log(JSON.stringify({pass:"beam-spectrum",band,audit}));
    }
    await scene(w,"beam-no-accents","GROOVE",{level:.55});
    await wait(230);
    hashes.push(await snapshot(w,"beam-spectrum-off"));
    verifyCaptureDiversity("beam-spectrum",hashes);
   });
  }
  if(mode==="all"||mode==="dj"){
   // Fixed musical phrase/cameras make the free-hand vocal gesture comparable.
   // Static fixture is not a live set; inspect wrist, elbow, CDJ and headphones
   // in the actual PNG/JPEG captures, not merely different image hashes.
   for(const cam of [3,10]){
    const hashes=[];
    for(const vocal of [0.0,0.95]){
     await stage("new",{cam,state:"breakdown",beat:107.10,vocal},async(w,audit)=>{
      await wait(1500);
      hashes.push(await snapshot(w,"dj-cam-"+cam+"-vocal-"+vocal));
      console.log(JSON.stringify({pass:"dj-pose",cam,vocal,audit}));
     });
    }
    verifyCaptureDiversity("dj-cam-"+cam,hashes);
   }
   await stage("new",{cam:3},async(w,audit)=>{
    await ev(w,"("+inject+")()");
    const hashes=[];
    for(const level of [.12,.82]){
     await scene(w,"dj-real-meter","GROOVE",{level,attack:0});
     await has(w,"window.__festivalLastHud?.audio_detail_live===true","valid audio detail for mixer");
     await wait(900);
     hashes.push(await snapshot(w,"dj-meter-level-"+level));
     console.log(JSON.stringify({pass:"dj-meter",level,audit}));
    }
    verifyCaptureDiversity("dj-meter",hashes);
   });
  }
  if(mode==="micro-tower-visual"){
   const cam=Number(opt("micro-cam","0"));
   const refined=expectedNew==="8183dc4cd25accafd2138b2b3890713d56848ea6";
   await stage("new",{cam,program:28},async(w,audit)=>{
    await ev(w,"("+inject+")(true)");
    const traces=[];
    const micro=(band,gap)=>[10,30,50].map((age,i)=>({seq:8+i,band,strength:.94-i*.04,age_ms:age,gap_ms:gap}));
    const cases=[
      ["neutral",[],6,true,false,false,"GROOVE",{}],
      ["mid-fast",micro(1,43),6,true,true,refined,"GROOVE",{}],
      ["treble-fast",micro(2,43),6,true,true,refined,"GROOVE",{}],
      ["bass-fast",micro(0,43),6,true,true,false,"GROOVE",{}],
      ["treble-slow",micro(2,190),6,true,true,false,"GROOVE",{}],
      ["expired",micro(2,43),1500,false,false,false,"GROOVE",{}],
      ["confirmed-drop",micro(2,43),6,true,null,false,"DROP",{hard:true,id:101}]
    ];
    let initial=null;
    for(const [label,fixedMicro,audioAge,live,microActive,railActive,state,extras] of cases){
     await ev(w,"window.__qaPriorHud=window.__festivalLastHud;window.__qaPriorLight=window.__festivalLighting;setTestScene("+JSON.stringify({label,state,controlMode:true,quality:"vdj+audio",energy:state==="DROP"?94:62,control:null,fixedMicro,audioAge,...extras})+")",false,60000);
     const predicate="window.__festivalLastHud!==window.__qaPriorHud && window.__festivalLighting!==window.__qaPriorLight && window.__festivalLastHud?.source==='virtualdj' && window.__festivalLastHud?.state==="+JSON.stringify(state)+" && window.__festivalLastHud?.audio_detail_live==="+live;
     await until(()=>ev(w,predicate,false,60000),120000,label+" fresh HUD and lighting",150);
     const get=()=>ev(w,"({hud:window.__festivalLastHud,light:window.__festivalLighting})",false,60000);
     const first=await get();if(initial===null)initial=first.hud.drops;
     const wanted=initial+(state==="DROP"?1:0);
     let settled;
     try{settled=await until(async()=>{
      const x=await get(),l=x.light;
      if(!l||x.hud.drops!==wanted || l.curve!==0 || l.micro>4 || (l.microRails??0)>l.micro)return null;
      if(microActive!==null && (l.micro>0)!==microActive)return null;
      if(((l.microRails??0)>0)!==railActive)return null;
      return x;
     },120000,label+" exact micro slot and rail counts",150)}
     catch(e){FS.writeFileSync(P.join(out,"micro-tower-failure.json"),JSON.stringify({label,initial,refined,last:await get(),traces},null,2));throw e;}
     const hash=await snapshot(w,"tower-"+label);
     traces.push({label,cam,program:28,live:settled.hud.audio_detail_live,drops:settled.hud.drops,light:settled.light,hash});
     FS.writeFileSync(P.join(out,"micro-tower.json"),JSON.stringify({audit,refined,traces,notes:"Fixed synthetic micro snapshots. No native FPS or real-time audio latency."},null,2));
    }
   });
  }
  if(mode==="micro-led-visual"){
   const cam=Number(opt("micro-cam","0"));
   await stage("new",{cam,program:28},async(w,audit)=>{
    await ev(w,"("+inject+")(true)");
    const traces=[];
    const micro=(band,gap)=>[10,48,86].map((age,i)=>({seq:8+i,band,strength:.92-i*.05,age_ms:age,gap_ms:gap}));
    const cases=[["neutral",[],6,true],["mid-fast",micro(1,43),6,true],
      ["treble-fast",micro(2,43),6,true],["treble-slow",micro(2,190),6,true],
      ["expired",micro(2,43),1500,false]];
    let initial=null;
    for(const [label,fixedMicro,audioAge,live] of cases){
     await ev(w,"window.__qaPriorHud=window.__festivalLastHud;setTestScene("+JSON.stringify({label,state:"GROOVE",controlMode:true,quality:"vdj+audio",energy:62,control:null,fixedMicro,audioAge})+")",false,60000);
     await until(()=>ev(w,"window.__festivalLastHud!==window.__qaPriorHud && window.__festivalLastHud?.source==='virtualdj' && window.__festivalLastHud?.state==='GROOVE' && window.__festivalLastHud?.audio_detail_live==="+live,false,60000),120000,label,150);
     const first=await ev(w,"window.__festivalLastHud",false,60000);
     if(initial===null)initial=first.drops;
     await ev(w,"window.__qaPriorHud=window.__festivalLastHud",false,60000);
     await until(()=>ev(w,"window.__festivalLastHud!==window.__qaPriorHud",false,60000),90000,label+" settled HUD",150);
     const next=await ev(w,"window.__festivalLastHud",false,60000);
     A.equal(next.drops,initial,label+" false drop");A.equal(next.audio_detail_live,live);
     traces.push({label,cam,program:28,live:next.audio_detail_live,drops:next.drops,hash:await snapshot(w,"micro-"+label)});
     FS.writeFileSync(P.join(out,"micro-visual.json"),JSON.stringify({audit,traces,notes:"Fixed synthetic micro snapshots; not real-time musical latency."},null,2));
    }
   });
  }
  if(mode==="dj-control"){
   // Exact normal route. Step-clock software validation only.
   await stage("new",{production:true},async(w,audit)=>{
    await ev(w,"("+inject+")(true)");
    const neutral={filter_active:true,filter_position:.5,loop_active:false,effects_active:false,mix_overlap:0};
    const cases=[
      ["neutral",neutral,true,{},true],
      ["low-pass",{...neutral,filter_position:.02},true,{accents:true,band:1,gap:43},true],
      ["high-pass",{...neutral,filter_position:.99},true,{accents:true,band:2,gap:43},true],
      ["quarter-loop",{...neutral,loop_active:true,loop_beats:.25},true,{accents:true,band:2,gap:43},true],
      ["active-fx",{...neutral,effects_active:true},true,{accents:true,band:1,gap:55},true],
      ["deck-overlap",{...neutral,mix_overlap:.93},true,{},true],
      ["legacy-null",null,false,{},true],
      ["recover-control",neutral,true,{},true],
      ["expired",{...neutral,sample_age_ms:1400},false,{},true],
      ["wrong-deck",{...neutral,deck:2},false,{},true],
      ["audio-expired",neutral,true,{audioAge:1500},false],
      ["audio-null",neutral,true,{audioNull:true},false],
      ["recover-all",neutral,true,{accents:true,band:2,gap:43},true]
    ];
    const traces=[];
    const read=()=>ev(w,"window.__festivalLastHud",false,60000);
    const waitFor=async(label,state,control,audio,drops)=>{
     return until(async()=>{const h=await read();return h?.source==="virtualdj"&&h.state===state&&h.control_detail_live===control&&h.audio_detail_live===audio&&(drops===null||h.drops===drops)?h:null},120000,label,150);
    };
    const publish=async(label,state,control,ex={})=>{
     await ev(w,"window.__qaPriorHud=window.__festivalLastHud;setTestScene("+JSON.stringify({label,state,controlMode:true,quality:"vdj+audio",control,...ex})+")",false,60000);
     await until(()=>ev(w,"window.__festivalLastHud!==window.__qaPriorHud",false,60000),90000,label+" next HUD",150);
    };
    await publish("warmup","GROOVE",neutral);
    const initialDrops=(await waitFor("warmup","GROOVE",true,true,null)).drops;
    for(const [label,control,live,extras,audio] of cases){
     await publish(label,"GROOVE",control,extras);
     const hud=await waitFor(label,"GROOVE",live,audio,initialDrops);
     await ev(w,"window.__qaPriorHud=window.__festivalLastHud",false,60000);
     await until(()=>ev(w,"window.__festivalLastHud!==window.__qaPriorHud",false,60000),90000,label+" settled HUD",150);
     const next=await read();
     A.equal(next.drops,initialDrops,label+" false/duplicate drop");A.equal(next.control_detail_live,live);A.equal(next.audio_detail_live,audio);
     traces.push({label,live:next.control_detail_live,audio:next.audio_detail_live,drops:next.drops,state:hud.state,beat:await ev(w,"window.__signalBeat")});
     FS.writeFileSync(P.join(out,"dj-controls-progress.json"),JSON.stringify({audit,initialDrops,traces},null,2));
    }
    await publish("confirmed-drop","DROP",{...neutral,filter_position:.99,loop_active:true,loop_beats:.25,effects_active:true},{id:101,hard:true});
    const hud=await waitFor("confirmed-drop","DROP",true,true,initialDrops+1);
    await ev(w,"window.__qaPriorHud=window.__festivalLastHud",false,60000);
    await until(()=>ev(w,"window.__festivalLastHud!==window.__qaPriorHud",false,60000),90000,"drop settled",150);
    A.equal((await read()).drops,initialDrops+1);
    traces.push({label:"confirmed-drop",live:hud.control_detail_live,audio:hud.audio_detail_live,drops:hud.drops,state:hud.state});
    FS.writeFileSync(P.join(out,"dj-controls-result.json"),JSON.stringify({audit,initialDrops,traces,stepClock:true,notes:"synthetic functional route, no real latency or FPS"},null,2));
    console.log(JSON.stringify({pass:"dj-controls",traces}));
   });
  }
  if(mode==="seek-camera"){
   // A manually chosen angle has a short musical hold. A deck seek must
   // not expire that hold instantly or rewind the camera's planned travel.
   await stage("new",{},async(w,audit)=>{
    await ev(w,"("+inject+")()");
    await scene(w,"seek-warmup","GROOVE",{});
    await wait(1800);
    await w.call("Input.dispatchKeyEvent",{type:"keyDown",key:"v",code:"KeyV",windowsVirtualKeyCode:86});
    await wait(35);
    await w.call("Input.dispatchKeyEvent",{type:"keyUp",key:"v",code:"KeyV",windowsVirtualKeyCode:86});
    await has(w,"/câmera manual:/i.test(window.__festivalLastHud?.extra||'')","manual camera hold");
    const selected=await ev(w,"window.__festivalLastHud.extra");
    const before=await snapshot(w,"seek-before");
    const traces=[];
    for(const target of [500,20,1400]){
     await scene(w,"seek-"+target,"GROOVE",{seek:target});
     await wait(1600);
     const extra=await ev(w,"window.__festivalLastHud?.extra||''");
     A.equal(extra,selected,"Manual hold must survive deck seek");
     const hash=await snapshot(w,"seek-"+target);
     traces.push({target,extra,hash,fixtureBeat:await ev(w,"window.__signalBeat")});
    }
    FS.writeFileSync(P.join(out,"camera-seek.json"),JSON.stringify({selected,before,traces,audit},null,2));
    console.log(JSON.stringify({pass:"seek-camera",selected,traces,audit}));
   });
  }
  if(mode==="director"){
   // Sustained synthetic music across multiple camera phrases. Inspect
   // the actual director's shots; no forced camera in this QA mode.
   for(const variant of (roots[1]?["stock","new"]:["new"])){
    await stage(variant,{},async(w,audit)=>{
     await ev(w,"("+inject+")()");
     const timeline=[],photos=new Set(),start=Date.now();
     let prev="";
     for(const [label,state,ms,extras] of [
      ["groove","GROOVE",24000,{}],
      ["high","HIGH_ENERGY",18000,{hard:true,accents:true}],
      ["break","BREAKDOWN",16000,{}],
      ["drop","DROP",9000,{id:101,hard:true}]
     ]){
      await scene(w,label,state,extras);
      const untilTime=Date.now()+ms;
      while(Date.now()<untilTime){
       const extra=await ev(w,"window.__festivalLastHud?.extra||''");
       const name=extra.match(/câmera diretor:\s*([^·|\n]+)/i)?.[1]?.trim()||"";
       if(name&&name!==prev){
        timeline.push({name,state,ms:Date.now()-start});prev=name;
        if(!photos.has(name)&&photos.size<10){
         photos.add(name);await wait(450);
         await snapshot(w,"director-"+variant+"-"+photos.size);
        }
       }
       await wait(230);
      }
     }
     FS.writeFileSync(P.join(out,"director-"+variant+".json"),JSON.stringify({timeline,audit},null,2));
     console.log(JSON.stringify({pass:"director",variant,cuts:timeline.length,distinct:new Set(timeline.map(x=>x.name)).size,timeline}));
     A(new Set(timeline.map(x=>x.name)).size>=5,"Expected varied actual director shots: "+JSON.stringify(timeline));
    });
   }
  }
  if(mode==="all"||mode==="perf"){
   let old;
   if(roots[1])await stage("stock",{wide:true},async(w,a)=>{old=await perf(w,a,false,"stock");});
   const assertStrict=stats=>{
    if(!strict)return;
    A(stats.fps>=58,"Native 1080p FPS below 58: "+JSON.stringify(stats));
    A(stats.p95<=20,"Frame p95 above 20 ms: "+JSON.stringify(stats));
    A(stats.over50<=Math.max(1,Math.floor(seconds/20)),"Too many long frames: "+JSON.stringify(stats));
   };
   await stage("new",{wide:true},async(w,a)=>{const stats=await perf(w,a,false,"candidate");
    if(old){
     console.log(JSON.stringify({comparison:{fpsDelta:stats.fps-old.fps,p95Delta:stats.p95-old.p95,newLongFrames:stats.over50-old.over50}}));
     if(strict)A(stats.fps>=old.fps*0.97,"Candidate lost more than 3 percent versus baseline");
    }
    assertStrict(stats);
   });
   await stage("new",{},async(w,a)=>{assertStrict(await perf(w,a,true,"candidate-fpv"));});
  }
 }finally{await clean();}
})().catch(e=>{console.error(e.stack||String(e));process.exitCode=1;});

