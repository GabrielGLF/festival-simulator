import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const html = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
const script = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)]
  .find(m => m[1].includes('window.__readFestivalResumeEpoch'))?.[1];
assert(script);

function harness() {
  let now = 0, next = 0;
  const timers = new Map(), instances = [], events = new Map();
  const document = {
    hidden:false,
    addEventListener(name, fn) {
      const list = events.get(name) || [];
      list.push(fn); events.set(name, list);
    }
  };
  const window = {};
  class Source {
    constructor(url) {
      assert.equal(url,'http://127.0.0.1:5001/events');
      this.events = new Map(); this.closed = false; instances.push(this);
    }
    addEventListener(name, fn) {this.events.set(name,fn);}
    close(){this.closed=true;}
    data(value, event='message'){
      const fn=event==='message'?this.onmessage:this.events.get(event);
      fn?.({data: value});
    }
  }
  function add(fn, delay, period=0) {
    const id=++next;
    timers.set(id,{fn,at:now+delay,period});
    return id;
  }
  function tick(ms) {
    const end=now+ms;
    for(;;){
      const due=[...timers].filter(([,t])=>t.at<=end).sort((a,b)=>a[1].at-b[1].at)[0];
      if(!due)break;
      const [id,t]=due; now=t.at;
      if(t.period)t.at+=t.period;else timers.delete(id);
      t.fn();
    }
    now=end;
  }
  function visibility(hidden){
    document.hidden=hidden;
    for(const fn of events.get('visibilitychange')||[])fn();
  }
  vm.runInNewContext(script,{window,document,URLSearchParams,location:{search:''},
    performance:{now:()=>now},EventSource:Source,
    setTimeout:(fn,ms)=>add(fn,ms),setInterval:(fn,ms)=>add(fn,ms,ms)});
  return {window,instances,tick,visibility};
}

test('healthy push keeps original raw JSON and sequence and never reconnects',()=>{
  const h=harness(),s=h.instances[0];
  s.onopen();
  for(let i=0;i<20;i++){
    h.tick(500);
    s.data(JSON.stringify({beat:i}),i%2===0?'music':'music_update');
  }
  assert.equal(h.instances.length,1);
  assert.equal(h.window.__readFestivalSeq(),20);
  assert.equal(h.window.__readFestivalJson(),'{"beat":19}');
});

test('open but silent stream is renewed; a queued message/error from old socket is ignored',()=>{
  const h=harness(),old=h.instances[0];
  old.onopen();old.data('{"beat":1}');
  h.tick(2999);assert.equal(old.closed,false);
  h.tick(1);assert.equal(old.closed,true);
  h.tick(500);const live=h.instances[1];
  assert(live);
  old.data('{"beat":999}');old.onerror();
  assert.equal(live.closed,false);
  assert.equal(h.window.__readFestivalJson(),'{"beat":1}');
  live.data('{"beat":2}');
  assert.equal(h.window.__readFestivalSeq(),2);
  assert.equal(h.window.__readFestivalJson(),'{"beat":2}');
});

test('unopened connection and heartbeat-only traffic renew with capped backoff',()=>{
  const h=harness();let source=h.instances[0];
  source.data('ping');assert.equal(h.window.__readFestivalSeq(),0);
  h.tick(3000);assert(source.closed);
  h.tick(500);source=h.instances[1];source.onopen();
  h.tick(3500);assert(source.closed);
  h.tick(999);assert.equal(h.instances.length,2);
  h.tick(1);assert.equal(h.instances.length,3);
  const latest=h.instances[2];latest.data('{"bpm":140}');latest.onerror();
  h.tick(499);assert.equal(h.instances.length,3);
  h.tick(1);assert.equal(h.instances.length,4,'fresh music resets retry to 500 ms');
});

test('visibility suspension does not reconnect in background and restores stale stream on return',()=>{
  const h=harness(),source=h.instances[0];source.onopen();source.data('{"beat":5}');
  h.visibility(true);h.tick(10000);
  assert.equal(h.instances.length,1);assert.equal(source.closed,false);
  h.visibility(false);assert(source.closed);
  assert.equal(h.window.__readFestivalResumeEpoch(),1);
  h.tick(500);h.instances[1].data('{"beat":28}');
  assert.equal(h.window.__readFestivalSeq(),2);
  assert.equal(h.window.__readFestivalJson(),'{"beat":28}');
});

test('repeated errors schedule exactly one retry with maximum 5 s delay',()=>{
  const h=harness();
  for(const delay of [500,1000,2000,4000,5000,5000]){
    const before=h.instances.length,s=h.instances.at(-1);
    s.onerror();s.onerror();
    h.tick(delay-1);assert.equal(h.instances.length,before);
    h.tick(1);assert.equal(h.instances.length,before+1);
  }
});
