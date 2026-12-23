import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
const html = fs.readFileSync(new URL('../index.html', import.meta.url), 'utf8');
const source = html.split('// BEGIN FESTIVAL_BACKEND_RECOVERY')[1].split('// END FESTIVAL_BACKEND_RECOVERY')[0];
const make = vm.runInNewContext(source+'\nmakeBackendRecovery;');
function storage() {
  const map = new Map();
  return {getItem:k=>map.get(k)??null,setItem:(k,v)=>map.set(k,v),removeItem:k=>map.delete(k)};
}
test('fallback persists immediately, then expires only on future navigation',()=>{
  const s=storage();let now=123456;
  const get=()=>make(()=>s,'/r1/show3d_webgpu.js',()=>now);
  assert.equal(get().get(),false);
  assert.equal(get().set(),true);
  now+=119999;
  assert.equal(get().get(),true);
  now+=1;
  assert.equal(get().get(),false);
});
test('new revision retries hardware even during previous cooldown',()=>{
  const s=storage();
  assert.equal(make(()=>s,'/r1/show3d_webgpu.js',()=>100).set(),true);
  assert.equal(make(()=>s,'/r2/show3d_webgpu.js',()=>101).get(),false);
  assert.equal(make(()=>s,'/r1/show3d_webgpu.js',()=>101).get(),true);
});
test('legacy, malformed, future and denied storage cannot pin old fallback',()=>{
  const s=storage(), t=make(()=>s,'/r1',()=>100);
  for (const value of ['1','broken','{"revision":"/r1","at":101}','{"revision":"/r1","at":"no"}']){
    s.setItem('festivalWebgpuFailed',value);assert.equal(t.get(),false);
  }
  t.set();assert.equal(t.get(),true);t.clear();assert.equal(t.get(),false);
  const denied=make(()=>{throw Error('denied')},'/r1');
  assert.equal(denied.get(),false);assert.equal(denied.set(),false);
  assert.doesNotThrow(()=>denied.clear());
  const silentFailure=make(()=>({getItem:()=>null,setItem:()=>{}}),'/r1');
  assert.equal(silentFailure.set(),false);
});
