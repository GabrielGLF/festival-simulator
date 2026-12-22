import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const html=readFileSync(new URL('../index.html',import.meta.url),'utf8');
const script=[...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].find(m=>m[1].includes('window.__readFestivalResumeEpoch'))?.[1];
assert(script);

function fixture(){
  let now=0,next=0;
  const timers=new Map(), events=new Map(), requests=[], sources=[];
  const window={}, document={hidden:false,addEventListener(k,fn){const ls=events.get(k)||[];ls.push(fn);events.set(k,ls);}};
  class Source{constructor(){sources.push(this);}addEventListener(){}close(){}}
  function timer(fn,delay,repeat=0){const id=++next;timers.set(id,{fn,at:now+delay,repeat});return id;}
  function tick(ms){
    const end=now+ms;
    while(true){const d=[...timers].filter(([,t])=>t.at<=end).sort((a,b)=>a[1].at-b[1].at)[0];if(!d)break;
      const [id,t]=d;now=t.at;if(t.repeat)t.at+=t.repeat;else timers.delete(id);t.fn();}
    now=end;
  }
  function fetch(url,opts){
    assert.equal(url,'http://127.0.0.1:5001/music');assert.equal(opts.cache,'no-store');
    // Deliberately don't honor abort: callbacks already queued may still
    // complete. The ownership check must guard even that worst case.
    return new Promise(resolve=>requests.push({signal:opts.signal, resolve}));
  }
  vm.runInNewContext(script,{window,document,URLSearchParams,location:{search:''},
    performance:{now:()=>now},EventSource:Source,AbortController,fetch,
    setTimeout:(fn,ms)=>timer(fn,ms),setInterval:(fn,ms)=>timer(fn,ms,ms),clearTimeout:id=>timers.delete(id)});
  function visibility(hidden){document.hidden=hidden;for(const fn of events.get('visibilitychange')||[])fn();}
  const flush=()=>new Promise(r=>setImmediate(r));
  async function respond(r,text,ok=true){r.resolve({ok,text:async()=>text});await flush();}
  return {window,requests,sources,tick,visibility,respond,flush};
}

test('one in-flight fallback with a hard deadline, then recovery',async()=>{
  const h=fixture(),w=h.window;
  w.__festivalPollMusic();w.__festivalPollMusic();
  assert.equal(h.requests.length,1);
  h.tick(749);w.__festivalPollMusic();assert.equal(h.requests.length,1);
  h.tick(1);assert(h.requests[0].signal.aborted);
  w.__festivalPollMusic();assert.equal(h.requests.length,2);
  await h.respond(h.requests[0],'{"beat":999}');
  assert.equal(w.__takeFestivalPollJson(),null);
  await h.respond(h.requests[1],'{"beat":2}');
  assert.equal(w.__takeFestivalPollJson(),'{"beat":2}');
  assert.equal(w.__takeFestivalPollJson(),null);
  assert.equal(w.__readFestivalSeq(),0,'fallback is not misclassified as SSE');
});

test('a response body that hangs is also aborted, stale completion cannot release the next slot',async()=>{
  const h=fixture(),w=h.window;
  w.__festivalPollMusic();let finish;
  h.requests[0].resolve({ok:true,text:()=>new Promise(r=>finish=r)});
  await h.flush();h.tick(750);
  assert(h.requests[0].signal.aborted);
  w.__festivalPollMusic();finish('{"beat":99}');await h.flush();
  w.__festivalPollMusic();assert.equal(h.requests.length,2);
  assert.equal(w.__takeFestivalPollJson(),null);
  await h.respond(h.requests[1],'{"beat":3}');
  assert.equal(w.__takeFestivalPollJson(),'{"beat":3}');
});

test('fresh SSE discards pending and queued fallback without overwriting musical sequence',async()=>{
  const h=fixture(),w=h.window;
  w.__festivalPollMusic();await h.respond(h.requests[0],'{"beat":1}');
  w.__festivalPollMusic();
  h.sources[0].onmessage({data:'{"beat":2}'});
  assert(h.requests[1].signal.aborted);
  await h.respond(h.requests[1],'{"beat":999}');
  assert.equal(w.__takeFestivalPollJson(),null);
  assert.equal(w.__readFestivalJson(),'{"beat":2}');assert.equal(w.__readFestivalSeq(),1);
});

test('hidden tab cancels and drops stale replies; foreground starts anew',async()=>{
  const h=fixture(),w=h.window;
  w.__festivalPollMusic();h.visibility(true);assert(h.requests[0].signal.aborted);
  h.tick(1000);w.__festivalPollMusic();assert.equal(h.requests.length,1);
  await h.respond(h.requests[0],'{"beat":5}');h.visibility(false);
  assert.equal(w.__takeFestivalPollJson(),null);w.__festivalPollMusic();
  await h.respond(h.requests[1],'{"beat":6}');h.tick(181);
  assert.equal(w.__takeFestivalPollJson(),null);
  w.__festivalPollMusic();await h.respond(h.requests[2],'{"beat":7}');
  assert.equal(w.__takeFestivalPollJson(),'{"beat":7}');
});

test('non-OK and non-object responses release the slot without publishing stale data',async()=>{
  const h=fixture(),w=h.window;
  w.__festivalPollMusic();await h.respond(h.requests[0],'{"beat":90}',false);
  assert.equal(w.__takeFestivalPollJson(),null);
  w.__festivalPollMusic();await h.respond(h.requests[1],'ping');
  assert.equal(w.__takeFestivalPollJson(),null);
  w.__festivalPollMusic();await h.respond(h.requests[2],'{"beat":8}');
  assert.equal(w.__takeFestivalPollJson(),'{"beat":8}');
});
