#!/usr/bin/env python3
"""Evidence for the two fixed ornamental rails formerly over program 28.
Fixed frontal camera, beat=100.15, HIGH, 960x540. Not a general LED quality
test: the artist must also inspect the complete before/after images.
"""
import argparse
import json
from pathlib import Path
from PIL import Image, ImageDraw

ROIS = [(x0,y0,x0+36,y1) for x0 in (307,617) for y0,y1 in ((255,259),(296,299),(337,340))]

def warm_count(im,box):
    return sum(45 < r < 180 and r > 1.15*g and g > 1.15*b
               for r,g,b in im.crop(box).convert("RGB").getdata())

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("before",type=Path)
    ap.add_argument("after",type=Path)
    ap.add_argument("--out",type=Path,required=True)
    a=ap.parse_args()
    before,after=[Image.open(p).convert("RGB") for p in (a.before,a.after)]
    if before.size!=(960,540) or after.size!=(960,540):
        raise SystemExit("requires exact frontal 960x540 frames")
    stats=[]
    for roi in ROIS:
        old,new=warm_count(before,roi),warm_count(after,roi)
        area=(roi[2]-roi[0])*(roi[3]-roi[1])
        stats.append(dict(roi=roi,old=old,new=new,area=area,ratio=new/max(1,old)))
    total_old=sum(r["old"] for r in stats); total_new=sum(r["new"] for r in stats)
    setup_ok=all(r["old"]>=r["area"]*0.35 for r in stats)
    cleared=sum(r["ratio"]<=0.40 for r in stats)
    pass_check=setup_ok and total_new<=0.35*total_old and cleared>=5
    report=dict(probe="R50 warm horizontal rail signature, program 28",before=str(a.before),after=str(a.after),setup_ok=setup_ok,total_before=total_old,total_after=total_new,cleared_rois=cleared,pass_check=pass_check,rois=stats)
    a.out.mkdir(parents=True,exist_ok=True)
    (a.out/"sightlines.json").write_text(json.dumps(report,indent=2)+"\n")
    out=Image.new("RGB",(960,1080))
    out.paste(before,(0,0));out.paste(after,(0,540))
    draw=ImageDraw.Draw(out)
    for y,caption in [(0,"ANTES"),(540,"DEPOIS")]:
        draw.rectangle((8,y+8,130,y+31),fill=(10,10,10));draw.text((15,y+12),caption,fill=(255,255,255))
    out.save(a.out/"sightlines-full.png")
    # Enlarged screen region, no retouch or generated imagery.
    crop=(265,230,695,365)
    detail=Image.new("RGB",(860,540))
    detail.paste(before.crop(crop).resize((860,270),Image.Resampling.NEAREST),(0,0))
    detail.paste(after.crop(crop).resize((860,270),Image.Resampling.NEAREST),(0,270))
    detail.save(a.out/"sightlines-detail.png")
    print(json.dumps(report,indent=2))
    return 0 if pass_check else 1
if __name__=="__main__":raise SystemExit(main())
