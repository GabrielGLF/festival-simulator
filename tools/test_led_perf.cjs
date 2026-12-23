// LED framing acceptance in isolated Chromium, Node 22+. Usage: node this.cjs NEW [STOCK] [--mode=all|fit|sky|crowd|crowd-contrast|wristbands|dj|dj-control|beam|director|seek-camera|perf] [--strict] [--seconds=20] [--out=DIR]
"use strict";
const A=require("node:assert/strict"),C=require("node:crypto"),FS=require("node:fs"),P=require("node:path"),OS=require("node:os");
const {spawn}=require("node:child_process"),H=require("node:http"),{setTimeout:wait}=require("node:timers/promises");
const argv=process.argv.slice(2), opt=(n,d)=>argv.find(a=>a.startsWith("--"+n+"="))?.slice(n.length+3)||d;
const roots=argv.filter(s=>!s.startsWith("--")).map(p=>FS.realpathSync(P.resolve(p)));
A(roots.length>0&&roots.length<=2,"Specify candidate directory and optional baseline directory");
const mode=opt("mode","all"),seconds=Number(opt("seconds","20")),out=P.resolve(opt("out","festival-signal-qa"));
A(["all","fit","sky","crowd","crowd-contrast","wristbands","dj","dj-control","beam","director","seek-camera","perf"].includes(mode));A(seconds>=10&&seconds<=90);
const soft=argv.includes("--software"), strict=argv.includes("--strict");
const width=Number(opt("width","1920")),height=Math.round(width*9/16);
A(Number.isInteger(width)&&width>=640&&width<=3840);
A(!strict||(!soft&&width===1920&&(mode==="all"||mode==="perf")),"Strict gate requires native 1080p hardware WebGPU and a performance run");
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
 const flags=["--headless=new","--window-size="+width+","+height,"--force-device-scale-factor=1","--remote-debugging-port=0","--user-data-dir="+profile,
  "--no-first-run","--disable-default-apps","--disable-extensions","--disable-background-networking","--no-default-browser-check","--disable-background-timer-throttling","--disable-renderer-backgrounding","--mute-audio"];
 flags.push(...(soft?["--enable-unsafe-webgpu","--enable-unsafe-swiftshader","--use-angle=swiftshader","--enable-features=Vulkan","--disable-vulkan-surface"]:["--enable-gpu","--disable-software-rasterizer"]));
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
async function stage(variant,{wide=false,program=null,cam=null,firework=null,age=2.2,state=null,beat=4.35,vocal=null,director=false}={},run){
 const {targetId}=await browser.call("Target.createTarget",{url:"about:blank"});
 const tab=await until(async()=>(await(await fetch(debug+"/json/list")).json()).find(x=>x.id===targetId),10000,"test tab");
 const w=await cdp(tab.webSocketDebuggerUrl),errors=[];
 try {
  w.on("Runtime.exceptionThrown",e=>errors.push(e.exceptionDetails.exception?.description||e.exceptionDetails.text));
  w.on("Runtime.consoleAPICalled",e=>{const m=e.args.map(a=>a.description||a.value).join(" ");if(e.type==="error"&&/panicked|device lost|render pipeline|uncaught|validation error/i.test(m))errors.push(m);});
  await w.call("Runtime.enable");await w.call("Page.enable");await w.call("Network.enable");
  await w.call("Network.setBlockedURLs",{urls:["http://127.0.0.1:5001/*","http://localhost:5001/*","ws://*","wss://*","https://*"]});
  await w.call("Page.addScriptToEvaluateOnNewDocument",{source:"localStorage.setItem('festivalHudHidden','1');"});
  await w.call("Emulation.setDeviceMetricsOverride",{width,height,deviceScaleFactor:1,mobile:false});
  const fixtureState=state??(program!==null||firework!==null?"drop":null);
  const qa=["1"];
  if(director)qa.push("director=1");
  if(fixtureState)qa.push("state="+fixtureState,"beat="+beat);
  if(program!==null)qa.push("program="+program);
  if(firework!==null)qa.push("firework="+firework,"firework-age="+age);
  if(vocal!==null)qa.push("vocal="+vocal);
  if(cam!==null||wide)qa.push("cam="+(cam??5));
  const url=base+"/"+variant+"/?backend=webgpu&qa="+qa.join(",");
  const nav=await w.call("Page.navigate",{url});A(!nav.errorText,nav.errorText);
  await until(()=>ev(w,"window.__festivalLastHud && document.getElementById('loading')===null"),140000,variant+" first HUD");
  const audit=await ev(w,"(async()=>{const c=document.querySelector('#bevy'),a=await navigator.gpu.requestAdapter({powerPreference:'high-performance'}),i=a?.info;return {backend:window.__festivalBackend,vendor:i?.vendor,architecture:i?.architecture,fallback:i?.isFallbackAdapter??a?.isFallbackAdapter,canvas:[c?.width,c?.height],wasm:performance.getEntriesByType('resource').find(x=>x.name.endsWith('_bg.wasm'))?.name}})()",true);
  A.equal(audit.backend,"webgpu",JSON.stringify(audit));A.deepEqual(audit.canvas,[width,height]);A(audit.wasm?.includes("show3d_webgpu_bg.wasm"));
  if(!soft){A.equal(audit.vendor,"nvidia");A.notEqual(audit.fallback,true);}
  if(fixtureState) A.equal(await ev(w,"window.__festivalLastHud.state"),fixtureState.toUpperCase());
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
   const elapsed=now-last, gap=Number.isFinite(input.gap)?Math.max(43,input.gap):Math.max(43,146-20*(now-(input.start||now))/1000);
   if(elapsed>=gap){last=now;micro.push({seq:++count,band:Number.isInteger(input.band)&&input.band>=0&&input.band<=2?input.band:count%2+1,strength:.86,at:now,gap_ms:gap});}
  }else{micro=[];}
  micro=micro.filter(p=>now-p.at<=130).slice(-5);
  const silence=input.silence===true, hard=input.hard===true;
  const forecast=Number.isFinite(input.target)?Math.max(0,input.target-beat):null;
  const packet={
   timestamp:Date.now()/1000,protocol_version:3,signal_quality:"LIVE",source:input.controlMode?"virtualdj":"VirtualDJ",bridge_version:input.controlMode?"0.17.0":"0.16.0",
   ...(input.controlMode?{deck:1,control_detail:input.control?{deck:1,sample_age_ms:15,...input.control}:null}:{}),
   bpm,beat_phase:phase,beat_number:Math.floor(beat),playing:!input.paused,silence,silence_stage:silence?2:0,
   musical_state:input.state, drop_detected:input.state==="DROP",drop_armed:forecast!==null,
   state_reason:input.reason||"fixture",drop_source:hard?"audio":undefined,
   last_transition: input.id ? {from:"BUILDUP",to:"DROP",reason:input.reason||"impacto multi-sinal",beat: Math.floor(beat)}:null,
   beats_to_drop:forecast,next_drop_beat:forecast===null?null:input.target,
   low_energy: hard ? .72 : .12, mid_energy:.38,high_energy:.53,overall_energy:hard?.78:.50,
   festival_energy:input.state==="DROP" ? 91 : input.state==="BUILDUP" ? 70 : 39,
   event_seq:activeId,events:input.id&&events[input.id]?[events[input.id]]:[],
   instruments:{kick:hard && phase<.16 ? .91 : .09, bass:hard?.71:.08,snare:0,hat:0,vocal:input.state==="BREAKDOWN"?.66:0},
   audio_detail:{bands:[.17,.19,.24,.44,.46,.63,.58,.51],wave:Array(16).fill(.22),transients:Array(8).fill(input.attack??0),level:input.level??.2,
    silence,sample_age_ms:6,micro:micro.map(x=>({seq:x.seq,band:x.band,strength:x.strength,age_ms:now-x.at,gap_ms:x.gap_ms}))}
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
   origin=target-(performance.now()-start)*bpm/60000;
  }
  window.__signalInput={...obj,start:performance.now(),target:Number.isFinite(obj.forecast)?window.__signalBeat+obj.forecast:null};
  publish(); return window.__signalInput;
 };
 window.__signalTimer=setInterval(publish,1000/30);
 publish();
}
function snapshot(w,name){
 return w.call("Page.captureScreenshot",{format:"jpeg",quality:92,fromSurface:true,captureBeyondViewport:false},15000).then(r=>{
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
  if(mode==="all"||mode==="fit") {
   const hashes=[];
   for(const program of [9,12,19,20,22,23,24,25,26,27,28,29,30]) {
    await stage("new",{wide:true,program},async(w,audit)=>{
     hashes.push(await snapshot(w,"led-"+program.toString().padStart(2,"0")));
     console.log(JSON.stringify({pass:"fit",program,audit}));
    });
   }
   verifyCaptureDiversity("fit",hashes);
  }
  if(mode==="all"||mode==="sky"){
   const hashes=[];
   for(const firework of ["peony","chrysanthemum","willow","palm","comet","cascade"]){
    await stage("new",{cam:12,firework,age:firework==="comet"?0.65:2.2},async(w,audit)=>{
     hashes.push(await snapshot(w,"firework-"+firework));console.log(JSON.stringify({pass:"sky-capture",firework,audit}));
    });
   }
   verifyCaptureDiversity("sky",hashes);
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
  if(mode==="dj-control"){
   // Same live packet path as production, with isolated synthetic controls;
   // never talks to the user's actual VirtualDJ or Bridge. Camera is fixed
   // but not musical state: forcing a QA state purposely clears telemetry.
   await stage("new",{cam:5},async(w,audit)=>{
    await ev(w,"("+inject+")()");
    const neutral={filter_active:true,filter_position:.5,loop_active:false,effects_active:false,mix_overlap:0};
    await scene(w,"control-baseline","GROOVE",{controlMode:true,control:neutral});
    await has(w,"window.__festivalLastHud?.control_detail_live===true","fresh direct controls");
    await wait(800);
    const initialDrops=await ev(w,"window.__festivalLastHud.drops");
    const traces=[];
    const cases=[
      ["neutral",neutral,true],
      ["filter-extreme",{...neutral,filter_position:.99},true],
      ["quarter-loop",{...neutral,loop_active:true,loop_beats:.25},true],
      ["active-fx",{...neutral,effects_active:true},true],
      ["deck-overlap",{...neutral,mix_overlap:.93},true],
      ["release",neutral,true],
      ["legacy-null",null,false],
      ["expired",{...neutral,filter_position:.99,sample_age_ms:1400},false],
      ["wrong-deck",{...neutral,deck:2,filter_position:.99},false]
    ];
    for(const [label,control,live] of cases){
     await scene(w,"control-"+label,"GROOVE",{controlMode:true,control});
     await has(w,"window.__festivalLastHud?.control_detail_live==="+live,"control detail "+label);
     await wait(800);
     const hud=await ev(w,"window.__festivalLastHud");
     A.equal(hud.drops,initialDrops,"Direct controls must not invent a drop: "+label);
     const hash=await snapshot(w,"dj-control-"+label);
     traces.push({label,live:hud.control_detail_live,drops:hud.drops,state:hud.state,hash});
    }
    // Deliver a real synthetic director confirmation while strong controls
    // are present; HUD must register it, not suppress valid musical cues.
    await scene(w,"control-confirmed-drop","DROP",{controlMode:true,
       control:{...neutral,filter_position:.99,loop_active:true,loop_beats:.25,effects_active:true},id:101,hard:true});
    await has(w,"window.__festivalLastHud?.control_detail_live===true && window.__festivalLastHud?.drops>"+initialDrops,"genuine drop with controls");
    const hud=await ev(w,"window.__festivalLastHud");
    traces.push({label:"confirmed-drop",live:hud.control_detail_live,drops:hud.drops,state:hud.state,hash:await snapshot(w,"dj-control-confirmed-drop")});
    FS.writeFileSync(P.join(out,"dj-control.json"),JSON.stringify({audit,initialDrops,traces},null,2));
    console.log(JSON.stringify({pass:"dj-control",audit,initialDrops,traces}));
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

