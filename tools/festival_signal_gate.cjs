// O Sinal private Chromium acceptance; Node 22+. Usage: node this.cjs NEW [STOCK] [--mode=all|story|perf|demo] [--seconds=20] [--out=DIR]
"use strict";
const A=require("node:assert/strict"),FS=require("node:fs"),P=require("node:path"),OS=require("node:os");
const {spawn}=require("node:child_process"),H=require("node:http"),{setTimeout:wait}=require("node:timers/promises");
const argv=process.argv.slice(2), opt=(n,d)=>argv.find(a=>a.startsWith("--"+n+"="))?.slice(n.length+3)||d;
const roots=argv.filter(s=>!s.startsWith("--")).map(p=>FS.realpathSync(P.resolve(p)));
A(roots.length>0&&roots.length<=2,"Specify candidate directory and optional baseline directory");
const mode=opt("mode","all"),seconds=Number(opt("seconds","20")),out=P.resolve(opt("out","festival-signal-qa"));
A(["all","story","perf","demo"].includes(mode));A(seconds>=10&&seconds<=90);
const soft=argv.includes("--software");
const chrome=opt("chrome",process.env.FESTIVAL_CHROME||["C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe","C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe","/usr/bin/chromium","/usr/bin/google-chrome"].find(FS.existsSync));
A(chrome,"Use --chrome=PATH"); roots.forEach(p=>A(FS.existsSync(P.join(p,"index.html")))); FS.mkdirSync(out,{recursive:true});
const tmp=FS.realpathSync(OS.tmpdir()),prefix="festival-signal-qa-",profile=FS.mkdtempSync(P.join(tmp,prefix));
const inside=(base,file)=>{const rel=P.relative(base,file);return rel!==".."&&!rel.startsWith(".."+P.sep)&&!P.isAbsolute(rel)};
const mime={".html":"text/html; charset=utf-8",".js":"text/javascript; charset=utf-8",".mjs":"text/javascript; charset=utf-8",".wasm":"application/wasm",".png":"image/png",".webp":"image/webp"};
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
 const flags=["--headless=new","--window-size=1920,1080","--force-device-scale-factor=1","--remote-debugging-port=0","--user-data-dir="+profile,
  "--no-first-run","--disable-default-apps","--disable-extensions","--disable-background-networking","--no-default-browser-check","--disable-background-timer-throttling","--disable-renderer-backgrounding","--mute-audio","--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost"];
 flags.push(...(soft?["--enable-unsafe-swiftshader","--use-angle=swiftshader"]:["--enable-gpu","--disable-software-rasterizer"]));
 if(process.platform==="linux")flags.push("--no-sandbox","--disable-dev-shm-usage");
 processChrome=spawn(chrome,[...flags,"about:blank"],{windowsHide:true,stdio:"ignore"});let error;
 processChrome.on("error",e=>{error=e;});
 debug=await until(()=>{if(error)throw error;if(processChrome.exitCode!==null)throw Error("Chrome exited "+processChrome.exitCode);
  const f=P.join(profile,"DevToolsActivePort");if(!FS.existsSync(f))return null;
  const port=Number(FS.readFileSync(f,"utf8").split(/\r?\n/)[0]);return port?"http://127.0.0.1:"+port:null;
 },20000,"private Chromium debugger");
 const info=await(await fetch(debug+"/json/version")).json();browser=await cdp(info.webSocketDebuggerUrl);
 const system=await browser.call("SystemInfo.getInfo");
 console.log(JSON.stringify({chrome:info.Browser,gpu:system.gpu.devices[0],server:base}));
}
async function stage(variant,{story=false,wide=false}={},run){
 const {targetId}=await browser.call("Target.createTarget",{url:"about:blank"});
 const tab=await until(async()=>(await(await fetch(debug+"/json/list")).json()).find(x=>x.id===targetId),10000,"test tab");
 const w=await cdp(tab.webSocketDebuggerUrl),errors=[];
 try {
  w.on("Runtime.exceptionThrown",e=>errors.push(e.exceptionDetails.exception?.description||e.exceptionDetails.text));
  w.on("Runtime.consoleAPICalled",e=>{const m=e.args.map(a=>a.description||a.value).join(" ");if(e.type==="error"&&/panicked|device lost|render pipeline|uncaught|validation error/i.test(m))errors.push(m);});
  await w.call("Runtime.enable");await w.call("Page.enable");await w.call("Network.enable");
  await w.call("Network.setBlockedURLs",{urls:["http://127.0.0.1:5001/*","http://localhost:5001/*","ws://*","wss://*","https://*"]});
  await w.call("Page.addScriptToEvaluateOnNewDocument",{source:"localStorage.setItem('festivalHudHidden','1');window.__signalLog=[];"+(story?"window.__festivalProbeSignal = f => window.__signalLog.push({...f,label:window.__signalInput?.label,t:performance.now()});":"")});
  await w.call("Emulation.setDeviceMetricsOverride",{width:1920,height:1080,deviceScaleFactor:1,mobile:false});
  const url=base+"/"+variant+"/?backend=webgpu&qa=1"+(story?",signal=1,lights=1":"")+(wide?",cam=5":"");
  const nav=await w.call("Page.navigate",{url});A(!nav.errorText,nav.errorText);
  await until(()=>ev(w,"window.__festivalLastHud && document.getElementById('loading')===null"),140000,variant+" first HUD");
  const audit=await ev(w,"(async()=>{const c=document.querySelector('#bevy'),a=await navigator.gpu.requestAdapter({powerPreference:'high-performance'}),i=a?.info;return {backend:window.__festivalBackend,vendor:i?.vendor,architecture:i?.architecture,fallback:i?.isFallbackAdapter??a?.isFallbackAdapter,canvas:[c?.width,c?.height],wasm:performance.getEntriesByType('resource').find(x=>x.name.endsWith('_bg.wasm'))?.name}})()",true);
  A.equal(audit.backend,"webgpu",JSON.stringify(audit));A.deepEqual(audit.canvas,[1920,1080]);A(audit.wasm?.includes("show3d_webgpu_bg.wasm"));
  if(!soft){A.equal(audit.vendor,"nvidia");A.notEqual(audit.fallback,true);}
  if(story)await until(()=>ev(w,"window.__festivalSignal"),15000,"signal hook");
  await run(w,audit);
  A.deepEqual(errors,[],"Runtime errors in "+variant);
 }finally{w.close();await browser.call("Target.closeTarget",{targetId}).catch(()=>{});}
}


function inject() {
 const start=performance.now();
 const bpm=128;
 let origin=4, stamp=0, activeId=0, events={}, count=0, last=0, micro=[];
 window.__signalInput={label:"search",state:"BREAKDOWN",id:0};
 function publish(){
  const now=performance.now(), ms=(now-start), input=window.__signalInput;
  const beat=origin+ms*bpm/60000, phase=beat%1;
  if(input.id && input.id!==activeId){
   activeId=input.id;stamp=Date.now()/1000-(input.stale?2:0);
   events[activeId]={seq:activeId,type:"drop_impact",beat:Math.floor(beat),timestamp:stamp};
  }
  if(input.accents){
   const elapsed=now-last, gap=Math.max(43,146-20*(now-(input.start||now))/1000);
   if(elapsed>=gap){last=now;micro.push({seq:++count,band:count%2+1,strength:.86,at:now,gap_ms:gap});}
  }else{micro=[];}
  micro=micro.filter(p=>now-p.at<=130).slice(-5);
  const silence=input.silence===true, hard=input.hard===true;
  const forecast=Number.isFinite(input.target)?Math.max(0,input.target-beat):null;
  const packet={
   timestamp:Date.now()/1000,protocol_version:3,signal_quality:"LIVE",source:"VirtualDJ",bridge_version:"0.16.0",
   bpm,beat_phase:phase,beat_number:Math.floor(beat),playing:!input.paused,silence,silence_stage:silence?2:0,
   musical_state:input.state, drop_detected:input.state==="DROP",drop_armed:forecast!==null,
   state_reason:input.reason||"fixture",drop_source:hard?"audio":undefined,
   last_transition: input.id ? {from:"BUILDUP",to:"DROP",reason:input.reason||"impacto multi-sinal",beat: Math.floor(beat)}:null,
   beats_to_drop:forecast,next_drop_beat:forecast===null?null:input.target,
   low_energy: hard ? .72 : .12, mid_energy:.38,high_energy:.53,overall_energy:hard?.78:.50,
   festival_energy:input.state==="DROP" ? 91 : input.state==="BUILDUP" ? 70 : 39,
   event_seq:activeId,events:input.id&&events[input.id]?[events[input.id]]:[],
   instruments:{kick:hard && phase<.16 ? .91 : .09, bass:hard?.71:.08,snare:0,hat:0,vocal:input.state==="BREAKDOWN"?.66:0},
   audio_detail:{bands:[.17,.19,.24,.44,.46,.63,.58,.51],wave:Array(16).fill(.22),transients:Array(8).fill(0),level:.2,
    silence,sample_age_ms:6,micro:micro.map(x=>({seq:x.seq,band:x.band,strength:x.strength,age_ms:now-x.at,gap_ms:x.gap_ms}))}
  };
  window.__signalBeat=beat;
  window.__festivalMusicJson=JSON.stringify(packet);
  window.__festivalMusicSeq++;
 }
 window.setTestScene = obj=>{
  window.__signalInput={...obj,start:performance.now(),target:Number.isFinite(obj.forecast)?window.__signalBeat+obj.forecast:null};
  publish(); return window.__signalInput;
 };
 window.__signalTimer=setInterval(publish,1000/30);
 publish();
}
function snapshot(w,name){
 return w.call("Page.captureScreenshot",{format:"jpeg",quality:92,fromSurface:true,captureBeyondViewport:false},15000).then(r=>{
  FS.writeFileSync(P.join(out,name+".jpg"),Buffer.from(r.data,"base64"));
 });
}
const scene=async(w,label,state,extras={})=>ev(w,"setTestScene("+JSON.stringify({label,state,...extras})+")");
const has=(w,expr,label)=>until(()=>ev(w,expr),12000,label,45);
async function story(w,audit){
 await ev(w,"("+inject+")()");
 // Initial frames may show internal demo while no packet is present; establish live and baseline serial.
 await scene(w,"search","BREAKDOWN");
 await has(w,"window.__festivalSignal?.chapter==='search' && __signalLog.at(-1)?.label==='search'","Search");
 await wait(700);await snapshot(w,"01-search");
 const serial=(await ev(w,"window.__festivalSignal")).serial;
 // Deliver one synthetic gift through the actual WASM bridge function; never start TikTok or a websocket.
 await ev(w,"(function(){let pending=true; const old=window.__festivalTikTokGiftScreenNext;window.__festivalTikTokGiftScreenNext=()=>{if(pending){pending=false;return '@signal_fixture';}return old?.()||'';};})()");
 await has(w,"window.__festivalSignal?.gift===true", "existing gift foreground");
 await scene(w,"gift-lock","BUILDUP",{accents:true});
 await has(w,"window.__festivalSignal?.chapter==='lock' && window.__festivalSignal.gift", "chapter progress beneath gift");
 const is=(n,c)=>"window.__festivalSignal?.serial==="+n+" && window.__festivalSignal?.chapter==="+JSON.stringify(c);
 await scene(w,"approach","BUILDUP",{forecast:3.2,accents:true});
 await has(w,is(serial,"lock")+" && window.__festivalSignal.lock > .55 && !window.__festivalSignal.gift","armed Lock");
 await snapshot(w,"02-lock");
 // Stay in Lock past the original prediction. Fast PCM-style evidence must not confirm a release.
 await wait(3300);
 A.equal((await ev(w,"window.__festivalSignal")).serial,serial,"Forecast fired without confirmed impact");
 await scene(w,"canceled","BUILDUP",{accents:true});
 await wait(1200);
 A.equal((await ev(w,"window.__festivalSignal")).serial,serial,"Cancellation fired a reveal");
 // A removed cue can look like a DROP transition. Tagged soft reasons + no audible evidence must not open.
 await scene(w,"soft-false","DROP",{id:10,reason:"countdown de cue de drop",hard:false});
 await wait(800);
 A.equal((await ev(w,"window.__festivalSignal")).serial,serial,"Soft countdown edge fired a reveal");
 await scene(w,"rearmed-one","BUILDUP",{accents:true});
 await wait(1300);
 // Fresh event + DROP rising edge and genuine reason, then repeat packet ID at 30 Hz.
 await scene(w,"actual-one","DROP",{id:20,hard:true,reason:"impacto multi-sinal"});
 await has(w,is(serial+1,"reveal")+" && window.__festivalSignal.aperture > .53","fresh Reveal");
 await snapshot(w,"03-reveal");
 await has(w,is(serial+1,"echo"),"Echo after first reveal");
 await snapshot(w,"04-echo");
 await wait(750);
 A.equal((await ev(w,"window.__festivalSignal")).serial,serial+1,"Repeated impact/kicks reopened the aperture");
 await scene(w,"silence","BREAKDOWN",{silence:true});
 await has(w,is(serial+1,"dormant"),"genuine silence");
 await scene(w,"rearmed-two","BUILDUP",{accents:true});
 await wait(1450);
 await scene(w,"actual-two","DROP",{id:30,hard:true,reason:"impacto multi-sinal"});
 await has(w,is(serial+2,"reveal")+" && window.__festivalSignal.aperture > .53","second genuine drop");
 await scene(w,"paused-duplicate","DROP",{id:30,hard:true,paused:true});
 await has(w,is(serial+2,"dormant"),"pause and reused event");
 await scene(w,"resume-duplicate","DROP",{id:30,hard:true});
 await has(w,is(serial+2,"echo"),"resumed old drop settles in Echo");
 await wait(800);
 const events=await ev(w,"window.__signalLog");
 const accepted=events.filter(x=>x.serial>serial);
 A.equal(Math.max(...accepted.map(x=>x.serial)),serial+2);
 A(accepted.some(x=>x.label==="actual-one"&&x.chapter==="reveal"));
 A(accepted.some(x=>x.label==="actual-two"&&x.chapter==="reveal"));
 for(const x of events.filter(x=>["approach","canceled","soft-false"].includes(x.label))) A.notEqual(x.chapter,"reveal");
 for (const label of ["paused-duplicate","resume-duplicate"]) {
  const samples=events.filter(x=>x.label===label);
  A(!samples.slice(2).some(x=>x.chapter==="reveal"),label+" replayed");
 }
 FS.writeFileSync(P.join(out,"signal-story.json"),JSON.stringify({audit,initialSerial:serial,events},null,2));
 console.log(JSON.stringify({pass:"story",initialSerial:serial,endingSerial:serial+2,frames:events.length,shots:4,audit}));
}
async function demo(w,audit){
 await has(w,"window.__festivalSignal?.chapter==='search' || window.__festivalSignal?.chapter==='lock'","unconnected demo narrative");
 await has(w,"window.__festivalSignal?.serial>0","unconnected demo actual release");
 console.log(JSON.stringify({pass:"demo",state:await ev(w,"window.__festivalSignal"),audit}));
}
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
  if(mode==="all"||mode==="story")await stage("new",{story:true,wide:true},story);
  if(mode==="demo")await stage("new",{story:true,wide:true},demo);
  if(mode==="all"||mode==="perf"){
   let old;
   if(roots[1])await stage("stock",{wide:true},async(w,a)=>{old=await perf(w,a,false,"stock");});
   await stage("new",{wide:true},async(w,a)=>{const stats=await perf(w,a,false,"candidate");
    if(old)console.log(JSON.stringify({comparison:{fpsDelta:stats.fps-old.fps,p95Delta:stats.p95-old.p95,newLongFrames:stats.over50-old.over50}}));
   });
   await stage("new",{},async(w,a)=>{await perf(w,a,true,"candidate-fpv");});
  }
 }finally{await clean();}
})().catch(e=>{console.error(e.stack||String(e));process.exitCode=1;});

