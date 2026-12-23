import test from 'node:test';
import assert from 'node:assert/strict';
import {clipDuration, confirmedDrop, cueFor, keepMoment, canStartMoment, extendForConfirmedDrop, pendingDropCue, captureHudFresh} from '../public/aftermovie_moments.mjs';

test('uses buildup, confirmed drop edges and dynamic changes over generic loudness', () => {
  const live = {playing:true,bpm:140,state:'GROOVE',energy:53};
  assert.equal(cueFor({...live, countdown:6}, live), 'buildup');
  assert.equal(cueFor({...live, countdown:14}, live), '');
  assert.equal(cueFor({...live, state:'DROP'}, live), 'drop');
  assert.equal(cueFor({...live, state:'DROP'}, {...live,state:'DROP'}), '');
  assert.equal(cueFor({...live, state:'HIGH_ENERGY'}, live), 'virada');
  assert.equal(cueFor({...live, energy:80}, live), 'pico');
  assert.equal(cueFor({...live, state:'DROP', silence:true}, live), '');
  assert.equal(cueFor({...live, state:'DROP', playing:false}, live), '');
});

test('reserves buildup frames and caps clip duration at low tempos', () => {
  assert.ok(clipDuration({bpm:140,countdown:6},'buildup') > clipDuration({bpm:140},'drop'));
  assert.equal(clipDuration({bpm:55,countdown:7},'buildup'),14000);
  assert.equal(clipDuration({bpm:200},'drop'),6500);
});

test('bounded ranked footage favors confirmed drops and varied angles', () => {
  const m = (started, drop, shots) => ({started, kind:'pico', startEnergy:50, peak:90, shots:new Set(shots), drop});
  const inputs = [m(1,false,['wide']),m(2,true,['wide']),m(3,true,['wide','booth']),m(4,false,['wide','booth']),m(5,false,['wide'])];
  const results = inputs.reduce(keepMoment,[]);
  assert.deepEqual(results.map(x=>x.started), [3,2,4]);
  assert.equal(keepMoment([],m(7,true,[])).length, 1);
});

test('director serial distinguishes false drops and avoids replaying historic confirmations', () => {
  const old = {playing:true,state:'BUILDUP',energy:55,drops:4};
  const fake = {...old,state:'DROP',drop:true,energy:80};
  assert.equal(cueFor(fake, old), '');
  assert.equal(confirmedDrop(fake, old), false);
  assert.equal(confirmedDrop({...fake,drops:5}, fake), true);
  assert.equal(cueFor({...old,drops:5}, old), 'drop');
  assert.equal(confirmedDrop({...fake,drops:5}, null), false);
});

test('confirmed drop bypasses cooldown after a missed prediction; routine cues do not', () => {
  assert.equal(canStartMoment('buildup', 9000), false);
  assert.equal(canStartMoment('pico', 15000), false);
  assert.equal(canStartMoment('drop', 9000), true);
  assert.equal(canStartMoment('buildup', 16000), true);
  assert.equal(canStartMoment('', 20000), false);
});

test('late confirmation extends musical tail within original maximum length', () => {
  assert.equal(extendForConfirmedDrop(1000,11000,10800,{bpm:128}),15000);
  assert.equal(extendForConfirmedDrop(1000,12000,2000,{bpm:128}),12000);
  assert.equal(extendForConfirmedDrop(1000,15000,14990,{bpm:128}),15000);
});

test('fresh drop waits for recorder finalization but never survives pause or backlog', () => {
  assert.equal(pendingDropCue(1000,1200,true),true);
  assert.equal(pendingDropCue(1000,1751,true),false);
  assert.equal(pendingDropCue(1000,1200,false),false);
  assert.equal(pendingDropCue(-Infinity,1200,true),false);
  assert.equal(pendingDropCue(1000,900,true),false);
});

test('capture rejects frozen HUD and a suspended tracking interval, but tolerates normal jitter', () => {
  assert.equal(captureHudFresh(900, 1000, 920), true);
  assert.equal(captureHudFresh(0, 1250, 1200), true);
  assert.equal(captureHudFresh(0, 1251, 1200), false);
  assert.equal(captureHudFresh(1999, 2000, 700), false);
  for (const value of [undefined, NaN, Infinity, 1001]) {
    assert.equal(captureHudFresh(value, 1000, 920), false);
  }
});

test('after movie favors complementary families across the set over duplicate frontal drops', () => {
  const m = (started, peak, shots, drop=true) => ({started, kind:'pico', startEnergy:45, peak, shots:new Set(shots), drop});
  const result = [
    m(0, 99, ['frontal monumental','frontal aberto']),
    m(16000, 96, ['frontal aberto','frontal monumental']),
    m(32000, 95, ['frontal aberto','frontal monumental']),
    m(110000, 88, ['close da cabine','pista de celulares'])
  ].reduce(keepMoment,[]);
  assert.equal(result.length,3);
  assert.ok(result.every(c=>c.drop));
  assert.ok(result.some(c=>c.started===0)); // strongest never sacrificed
  assert.ok(result.some(c=>c.started===110000));
  assert.ok(result.some(c=>c.started===32000)); // spread over the set
});

test('variety never replaces a confirmed drop with a mere forecast and keeps bounded storage', () => {
  const m = (started, drop, shots) => ({started,kind:'virada',startEnergy:25,peak:98,shots:new Set(shots),drop});
  let selected = [];
  for (let i=0;i<120;i++) {
    const drop = i < 3 || i % 11 === 0;
    const clip = m(i*18000,drop,drop ? ['frontal aberto'] : ['hero do palco','FPV','pista baixa','cabine']);
    selected=keepMoment(selected,clip);
    assert.ok(selected.length<=3);
    if (i>=2) assert.ok(selected.every(c=>c.drop));
  }
});

test('a missing camera label does not count as repeated footage; original score breaks ties', () => {
  const m = (started, peak) => ({started,kind:'pico',startEnergy:0,peak,shots:new Set(),drop:true});
  const selected=[m(0,100),m(60000,99),m(120000,98),m(180000,97)].reduce(keepMoment,[]);
  assert.deepEqual(selected.map(c=>c.started),[0,60000,120000]);
});

test('drop priority holds even if a maximal non-drop score exceeds a weak confirmed drop', () => {
  const clips = [0, 1, 2].map(i=>({started:i*60000,kind:'drop',startEnergy:0,peak:0,shots:new Set(),drop:true}));
  clips.push({started:180000,kind:'virada',startEnergy:0,peak:100,shots:new Set(['a','b','c','d']),drop:false});
  const result=clips.reduce(keepMoment,[]);
  assert.equal(result.length,3);
  assert.ok(result.every(c=>c.drop));
});
