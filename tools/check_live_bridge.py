#!/usr/bin/env python3
"""Passive Festival Bridge acceptance, standard-library only.

Reads /health and /events on loopback; never sends DJ actions, changes audio
routing, starts/stops a bridge, accesses a microphone, or saves track metadata.
Use on Gabriel's Windows PC only when he returns and is playing VirtualDJ.
A real audio/FX gesture not performed during this sample is INCONCLUSIVE,
not a failed implementation. Does not measure visual FPS or synchronization.
"""
import argparse
import collections
import json
import math
import time
import urllib.request
from pathlib import Path

VERSION = "0.17.1"
CONTROL_FIELDS = ("filter_active","filter_position","loop_active","loop_beats",
                  "effects_active","mix_overlap")

def finite(n):
    return isinstance(n,(int,float)) and not isinstance(n,bool) and math.isfinite(n)

def percentile(values,p):
    if not values:return None
    v=sorted(values)
    return round(v[min(len(v)-1,math.ceil(len(v)*p)-1)],2)

class Observer:
    def __init__(self,version=VERSION):
        self.version=version
        self.count=0
        self.versions=collections.Counter()
        self.sources=collections.Counter()
        self.playing=0
        self.vdj_playing=0
        self.pcm=0
        self.valid_pcm=0
        self.audio_ages=[]
        self.gaps=[]
        self.last=None
        self.micro={}
        self.control=collections.defaultdict(set)
        self.control_ages=[]
        self.invalid=collections.Counter()
        self.reasons=collections.Counter()
    def feed(self,p,at):
        if not isinstance(p,dict):self.invalid["packet"]+=1;return
        if self.last is not None:self.gaps.append((at-self.last)*1000)
        self.last=at
        self.count+=1
        version=p.get("bridge_version")
        self.versions[str(version)]+=1
        source=p.get("source")
        self.sources[source if source in ("virtualdj","virtualdj+audio","audio","demo") else "other"]+=1
        if not p.get("playing"):return
        self.playing+=1
        if source not in ("virtualdj","virtualdj+audio"):return
        self.vdj_playing+=1
        a=p.get("audio_detail")
        if isinstance(a,dict):
            self.pcm+=1
            age=a.get("sample_age_ms")
            arrays=[(a.get("bands"),8),(a.get("transients"),8),(a.get("wave"),16)]
            good=finite(age) and 0<=age<=250 and all(isinstance(x,list) and len(x)==n and all(finite(v) and 0<=v<=1 for v in x) for x,n in arrays)
            if good:
                self.valid_pcm+=1
                self.audio_ages.append(age)
                for hit in a.get("micro",[]) or []:
                    if not isinstance(hit,dict):self.invalid["micro"]+=1;continue
                    seq,band=hit.get("seq"),hit.get("band")
                    if isinstance(seq,int) and isinstance(band,int) and band in range(3):
                        self.micro.setdefault((seq,band),at)
                    else:self.invalid["micro"]+=1
            else:self.invalid["audio_detail"]+=1
        ctrl=p.get("control_detail")
        if isinstance(ctrl,dict):
            age=ctrl.get("sample_age_ms")
            if not (finite(age) and 0<=age<=1250):self.invalid["control_age"]+=1;return
            self.control_ages.append(age)
            for k in CONTROL_FIELDS:
                v=ctrl.get(k)
                if isinstance(v,bool):self.control[k].add(v)
                elif finite(v):self.control[k].add(round(v,2))
                elif v is not None:self.invalid["control_field"]+=1
        d=p.get("diagnostics") or {}
        dom=d.get("energy_domain")
        if dom in ("pcm","spectrum","demo","estimated","none"):self.reasons[dom]+=1
    def summary(self,health,elapsed,requested=None):
        source_coverage=self.vdj_playing/max(1,self.playing)
        pcm_coverage=self.valid_pcm/max(1,self.vdj_playing)
        known=self.versions and set(self.versions)=={self.version}
        duration_ok=requested is None or elapsed>=requested*.85
        real=bool(known and health.get("ok") and health.get("vdj_connected") and health.get("protocol_version")==3 and self.vdj_playing>=20 and source_coverage>=.8 and duration_ok and not self.invalid.get("stream_disconnect"))
        ctr={}
        for k in CONTROL_FIELDS:
            vals=self.control[k]
            ctr[k]={"distinct":len(vals),"status":"observed_change" if len(vals)>1 else "observed_steady" if vals else "not_observed"}
            if vals:
                ctr[k]["min"]=min(vals);ctr[k]["max"]=max(vals)
        return {
            "bridge_version_expected":self.version,"versions":dict(self.versions),
            "protocol":health.get("protocol_version"),"elapsed_s":round(elapsed,2),
            "packets":self.count,"sources":dict(self.sources),"duration_ok":duration_ok,
            "playing_packets":self.playing,"vdj_playing_packets":self.vdj_playing,
            "vdj_playing_coverage":round(source_coverage,3),
            "vdj_reported_transport":"pass" if real else "inconclusive",
            "packet_gap_ms_p50":percentile(self.gaps,.5),"packet_gap_ms_p95":percentile(self.gaps,.95),
            "pcm_valid_packets":self.valid_pcm,"pcm_valid_coverage":round(pcm_coverage,3),
            "pcm_status":"observed" if self.valid_pcm>=20 else "inconclusive",
            "pcm_age_ms_p95":percentile(self.audio_ages,.95),
            "unique_micro_notes_by_band":{str(b):sum(1 for _,band in self.micro if band==b) for b in range(3)},
            "control_age_ms_p95":percentile(self.control_ages,.95),"controls":ctr,
            "invalid_contract_fields":dict(self.invalid),
            "health_flags":{k:health.get(k) for k in ("ok","vdj_connected","audio_available","audio_signal","audio_detail_available","micro_rhythm_available")},
            "energy_domains":dict(self.reasons),
            "scope":"passive loopback telemetry; source is Bridge-reported and must be verified against actual VirtualDJ; real visual and latency acceptance is separate; no track titles or raw PCM saved"
        }

def self_test():
    health={"ok":True,"vdj_connected":True,"protocol_version":3}
    a=Observer()
    for i in range(30):
        a.feed({"bridge_version":VERSION,"source":"virtualdj+audio","playing":True,
                "audio_detail":{"sample_age_ms":35,"bands":[.1]*8,"transients":[.2]*8,"wave":[.3]*16,"micro":[{"seq":i//2,"band":2}]},
                "control_detail":{"sample_age_ms":20,"filter_active":i>15,"filter_position":i/30}},i*.033)
    s=a.summary(health,1)
    assert s["vdj_reported_transport"]=="pass" and s["pcm_status"]=="observed"
    assert s["unique_micro_notes_by_band"]["2"]==15 and s["controls"]["filter_active"]["status"]=="observed_change"
    assert s["controls"]["loop_active"]["status"]=="not_observed"
    assert a.summary(health,1,60)["vdj_reported_transport"]=="inconclusive"
    b=Observer()
    for i in range(30):b.feed({"bridge_version":VERSION,"source":"demo","playing":True},i*.033)
    assert b.summary(health,1)["vdj_reported_transport"]=="inconclusive"
    c=Observer();c.feed({"bridge_version":VERSION,"source":"virtualdj+audio","playing":True,"audio_detail":{"sample_age_ms":500},"control_detail":{"sample_age_ms":1300}},0)
    assert c.summary(health,1)["invalid_contract_fields"]=={"audio_detail":1,"control_age":1}
    print("PASS passive live Bridge observer self-test (synthetic only)")

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--port",type=int,default=5001);p.add_argument("--seconds",type=int,default=60)
    p.add_argument("--expected-version",default=VERSION);p.add_argument("--out",type=Path)
    p.add_argument("--self-test",action="store_true")
    a=p.parse_args()
    if a.self_test:self_test();return 0
    if not 1<=a.port<=65535 or not 10<=a.seconds<=180:p.error("seconds must be 10..180 and port 1..65535")
    base=f"http://127.0.0.1:{a.port}"
    op=urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with op.open(base+"/health",timeout=3) as response:health=json.load(response)
    if health.get("bridge_version")!=a.expected_version:
        raise SystemExit(f"Wrong Bridge version: {health.get('bridge_version')}; expected {a.expected_version}; no sample taken")
    o=Observer(a.expected_version);start=time.monotonic();deadline=start+a.seconds
    try:
        with op.open(base+"/events",timeout=4) as res:
            if "text/event-stream" not in res.headers.get("Content-Type",""):raise RuntimeError("not SSE")
            for line in res:
                if time.monotonic()>=deadline:break
                if line.startswith(b"data:"):
                    try:o.feed(json.loads(line[5:]),time.monotonic())
                    except (ValueError,TypeError):o.invalid["json"]+=1
    except (TimeoutError,OSError) as e:
        o.invalid["stream_disconnect"]+=1
    s=o.summary(health,time.monotonic()-start,a.seconds)
    report=json.dumps(s,indent=2)
    if a.out:a.out.write_text(report+"\n",encoding="utf-8")
    print(report)
    return 0 if s["vdj_reported_transport"]=="pass" else 2

if __name__=="__main__":raise SystemExit(main())
