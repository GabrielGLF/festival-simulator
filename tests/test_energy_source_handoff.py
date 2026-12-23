"""Regression for false drops when a detector changes normalization source."""
import importlib.util
from pathlib import Path
import unittest

spec=importlib.util.spec_from_file_location("festival_bridge",Path(__file__).resolve().parents[1]/"bridge/festival_bridge.py")
bridge=importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)

def drive(machine, start, stop, profile, cues=()):
    for tick in range(round(start*50),round(stop*50)+1):
        b=tick/50
        lo,energy,domain=profile(b)
        data=dict(now=b*60/126,playing=True,bpm=126,beatpos=b,
            energy=energy,low=lo,mid=.40,high=.3,kick=.9 if lo>.5 else .05,
            flux=.9 if lo>.5 else .05,trend=.0,filter=.5,eq_low=.5,
            deck=1,track_key="synthetic",cues=cues)
        if domain is not None:data["energy_domain"]=domain
        machine.update(data)

def drops(m):
    return [e for e in m.events if e["type"]=="drop_impact"]

class HandoffTests(unittest.TestCase):
    def test_same_number_jump_is_false_only_when_domain_changes(self):
        legacy=bridge.MusicStateMachine()
        same=bridge.MusicStateMachine()
        rebased=bridge.MusicStateMachine()
        for m,tag in ((legacy,None),(same,"pcm"),(rebased,"pcm")):
            drive(m,0,47.98,lambda _: (.13,35,tag))
        for m,tag in ((legacy,None),(same,"pcm"),(rebased,"spectrum")):
            drive(m,48,60,lambda _: (1.,85,tag))
        self.assertEqual(len(drops(legacy)),1)
        self.assertEqual(len(drops(same)),1) # Genuine same-source release.
        self.assertEqual(len(drops(rebased)),0)
        beats=[e["beat"] for e in rebased.events if e["type"]=="beat"]
        self.assertIn(48.,beats)
        self.assertIn(60.,beats)
        self.assertEqual(rebased.state,"HIGH_ENERGY")

    def test_actual_reactive_drop_after_rebaseline_still_works(self):
        m=bridge.MusicStateMachine()
        drive(m,0,31.98,lambda _: (.13,35,"pcm"))
        drive(m,32,43.98,lambda _: (.12,34,"spectrum"))
        drive(m,44,55,lambda _: (.90,92,"spectrum"))
        self.assertEqual([e["beat"] for e in drops(m)],[44.])

    def test_named_cue_and_already_confirmed_pulse_survive_switch(self):
        m=bridge.MusicStateMachine()
        cues=[{"pos":48.0,"name":"Drop"}]
        drive(m,0,47.98,lambda _: (.13,35,"pcm"),cues)
        drive(m,48,48.2,lambda _: (.98,90,"spectrum"),cues)
        self.assertEqual([e["beat"] for e in drops(m)],[48.])
        self.assertEqual(m.state,"DROP")
        previous_seq=m.event_seq
        drive(m,48.22,48.4,lambda _: (.96,90,"pcm"),cues)
        self.assertEqual(len(drops(m)),1)
        self.assertGreaterEqual(m.event_seq,previous_seq)
        self.assertTrue(m._snapshot(48.4*60/126,48.4)["drop_detected"])

    def test_seek_after_handoff_starts_current_evidence_clock(self):
        m=bridge.MusicStateMachine()
        drive(m,0,44.8,lambda _: (.13,35,"pcm"))
        drive(m,44.82,45.1,lambda _: (.8,80,"spectrum"))
        self.assertEqual(m._energy_first_full_beat,45)
        drive(m,2,15.98,lambda _: (.12,35,"spectrum"))
        drive(m,16,24,lambda _: (.92,92,"spectrum"))
        self.assertIn(16.,[e["beat"] for e in drops(m)])

    def test_coherent_silence_and_actual_pcm_return_keep_a_real_impact(self):
        m=bridge.MusicStateMachine()
        for tick in range(50*29):
            b=tick/50
            quiet=16<=b<20
            lo,energy,onset,level=(0.,0.,0.,0.) if quiet else (.93,90.,.9,.8)
            domain="pcm" if not quiet or bridge.coherent_pcm_quiet(True,False,0.,0.) else "spectrum"
            m.update(dict(now=b*60/126,playing=True,bpm=126,beatpos=b,
                energy=energy,low=lo,mid=0. if quiet else .60,high=.3,
                flux=onset,kick=onset,silence_level=level,silence_onset=onset,
                deck=1,track_key="real-silence",energy_domain=domain))
        self.assertEqual([e["beat"] for e in drops(m)],[20.])
        self.assertTrue(any(e["type"]=="silence_start" for e in m.events))
        self.assertTrue(any(e["type"]=="silence_end" for e in m.events))

    def test_quiet_capture_requires_recent_capture_and_corroboration(self):
        q=bridge.coherent_pcm_quiet
        self.assertTrue(q(True,False,.01,.03))
        self.assertTrue(q(True,False,None,None))
        self.assertFalse(q(True,False,.6,.6)) # incompatible live VDJ
        self.assertFalse(q(True,False,None,.4))
        self.assertFalse(q(False,False,0.,0.)) # device lost
        self.assertFalse(q(True,True,.0,.0)) # already audible PCM

if __name__=="__main__":unittest.main()
