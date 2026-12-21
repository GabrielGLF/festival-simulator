import test from 'node:test';
import assert from 'node:assert/strict';
import { TikTokGiftCues, giftVenue } from '../public/tiktok_gift_cues.mjs';
import { ScreenChatSample, screenComment } from '../public/tiktok_screen_chat.mjs';
import { normalizeTikTokEvent } from '../public/tiktok_live_events.mjs';

const gift = (giftWeight, name='@luanova') => ({kind:'gift',name,giftWeight});
const comment = (name='@luanova',screenText='QUE FESTIVAL!') => ({kind:'chat',name,screenText});

test('gift route follows final provider metadata, not body or cosmetic strength', () => {
  for(const [amount, venue] of [[undefined,'crowd'],[1,'crowd'],[99,'crowd'],[100,'screen'],[999,'screen'],[1000,'drone'],[50000,'drone'],[Infinity,'crowd'],['1000','crowd']])
    assert.equal(giftVenue(amount),venue);
  const data={uniqueId:'luanova',giftId:44,giftType:1,repeatEnd:false,repeatCount:10,diamondCount:100};
  assert.equal(normalizeTikTokEvent({event:'gift',data}),null);
  data.repeatEnd=true;
  assert.equal(giftVenue(normalizeTikTokEvent({event:'gift',data}).giftWeight),'drone');
  delete data.diamondCount;
  assert.equal(giftVenue(normalizeTikTokEvent({event:'gift',data}).giftWeight),'crowd');
});

test('bounded cues, gift priority, no stale play, validated viewer identity', () => {
  let now=0;
  const a=new TikTokGiftCues(()=>now);
  for(let i=0;i<200;i++) a.request(gift(100+i,'@test'+i));
  assert.equal(a.request(gift(1000,'<script>')),'crowd');
  assert.equal(a.takeScreenComment(()=> 'C|@u|TOP'),'');
  assert.equal(a.take('screen'),'@test199');
  assert.equal(a.take('screen'),'');
  a.request(gift(1000,'@nova'));
  assert.equal(a.take('drone'),'');
  now=6000;
  assert.equal(a.take('drone'),'@nova');
  a.request(gift(1000,'@outro'));
  now=61000;
  assert.equal(a.take('drone'),'');
  a.request(gift(100,'@teste'));
  a.clear();
  assert.equal(a.take('screen'),'');
});

test('approved short reactions only; ordinary comments never reach the screen interface', () => {
  for(const msg of ['oi https://www.tiktok.com','@viewer','boa noite 123','que set 😈','exemplo@ex.com','<b>QUE SET</b>','DROP! | VIRUS','Que set com piada','QUE SET'.repeat(70)])
    assert.equal(screenComment(msg),'');
  assert.equal(screenComment('Tá    insano!'),'TA INSANO!');
  assert.equal(screenComment(' que festival ?? '),'QUE FESTIVAL??');
  assert.equal(normalizeTikTokEvent({event:'chat',data:{uniqueId:'valid',comment:'hey raw chat'}}).screenText,undefined);
  assert.equal(normalizeTikTokEvent({event:'chat',data:{uniqueId:'valid',comment:'Que show!'}}).screenText,'QUE SHOW!');
});

test('random sample, release threshold, and separate gift vs comment cooldowns', () => {
  let now=0;
  let random=0.7;
  const sample=new ScreenChatSample(()=>now,()=>random);
  const gifts=new TikTokGiftCues(()=>now);
  assert.equal(sample.request(comment()),false);
  random=.05;
  assert.equal(sample.request(comment()),true);
  assert.equal(sample.request(comment('@two')),false);
  assert.equal(gifts.takeScreenComment(()=>sample.take()),'C|@luanova|QUE FESTIVAL!');
  now+=6001;
  assert.equal(sample.request(comment()),false);
  assert.equal(sample.request(comment('@two')),true);
  assert.equal(gifts.takeScreenComment(()=>sample.take()),'');
  gifts.request(gift(100));
  assert.equal(gifts.take('screen'),'@luanova');
  now=40000;
  assert.equal(gifts.takeScreenComment(()=>sample.take()),'');
  assert.equal(sample.request(comment('@demo'),true),true);
  assert.equal(gifts.takeScreenComment(()=>sample.take()),'C|@demo|QUE FESTIVAL!');
});
