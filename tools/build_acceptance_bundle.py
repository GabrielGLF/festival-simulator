#!/usr/bin/env python3
"""Build a deterministic local test bundle from two already verified artifacts.
No downloads, installs, process changes, or deployment. Use exact SHA revisions.
"""
import argparse
import hashlib
import json
from pathlib import Path
import zipfile

def digest(data):return hashlib.sha256(data).hexdigest()
def verified_inputs(root,manifest,revision):
    root=root.resolve()
    found={}
    for rel,meta in sorted(manifest["builds"][revision]["files"].items()):
        p=(root/rel).resolve()
        if not p.is_relative_to(root) or not p.is_file():raise ValueError(f"Unsafe or missing path: {rel}")
        b=p.read_bytes()
        if len(b)!=meta["bytes"] or digest(b)!=meta["sha256"]:raise ValueError(f"Hash mismatch: {rel}")
        found[rel]=b
    return found

def add(z,name,b):
    info=zipfile.ZipInfo(name,date_time=(2026,12,23,0,0,0))
    info.compress_type=zipfile.ZIP_DEFLATED
    info.external_attr=0o100644<<16
    z.writestr(info,b,compresslevel=5)

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    for name in ("candidate","baseline","manifest","bridge-dir","tools-dir","out"):
        ap.add_argument("--"+name,type=Path,required=True)
    ap.add_argument("--candidate-revision",required=True)
    ap.add_argument("--baseline-revision",required=True)
    a=ap.parse_args();m=json.loads(a.manifest.read_text())
    new,old=a.candidate_revision,a.baseline_revision
    if m["schema"]!=1 or new==old:raise ValueError("manifest schema/revisions")
    c=verified_inputs(a.candidate,m,new);b=verified_inputs(a.baseline,m,old)
    if c["revision.txt"].decode().strip()!=new:raise ValueError("candidate revision")
    if ("./"+old+"/show3d_webgpu.js") not in b["index.html"].decode():raise ValueError("baseline revision")
    manifest={"schema":1,"builds":{new:m["builds"][new],old:m["builds"][old]}}
    contents={**{"candidate/"+k:v for k,v in c.items()},**{"baseline/"+k:v for k,v in b.items()},
              "qa_release_manifest.json":(json.dumps(manifest,indent=2)+"\n").encode()}
    contents["test_led_perf.cjs"]=c["qa/test_led_perf.cjs"]
    contents["check_live_bridge.py"]=(a.tools_dir/"check_live_bridge.py").read_bytes()
    for f in ("festival_bridge.py","requirements-optional.txt"):
        contents["bridge-candidate/"+f]=(a.bridge_dir/f).read_bytes()
    args=f'candidate baseline --expected-new={new} --expected-stock={old} --manifest=qa_release_manifest.json'
    contents["01-VERIFICAR.cmd"]=('@echo off\r\ncd /d "%~dp0"\r\nnode test_led_perf.cjs '+args+' --verify-only\r\nexit /b %ERRORLEVEL%\r\n').encode()
    contents["02-TESTAR-RTX.cmd"]=('@echo off\r\ncd /d "%~dp0"\r\nnode test_led_perf.cjs '+args+' --mode=prod-perf --strict --visible --seconds=30 --out=aceite-rtx\r\nexit /b %ERRORLEVEL%\r\n').encode()
    contents["03-OBSERVAR-BRIDGE.cmd"]=('@echo off\r\ncd /d "%~dp0"\r\npython check_live_bridge.py --seconds=60 --out=bridge-aceite.json\r\nexit /b %ERRORLEVEL%\r\n').encode()
    contents["LEIA-ME.txt"]=(f"""FESTIVAL SIMULATOR - PACOTE DE ACEITE INTERNO (NAO PUBLICADO)
Revisao candidata: {new}
Baseline publicado: {old}

Somente testes; nao substituir o Festival instalado nem a pasta de Bridge.
Node.js 22+ e Chrome instalado; Python 3.9+ para o observador.
Nenhuma dependência e instalada por este pacote.
1. Extrair todo o ZIP em pasta nova. Executar 01-VERIFICAR.cmd em terminal.
   Confere 12 arquivos do candidato e 10 da versao publicada antes de abrir Chrome.
2. No PC RTX, sem gravação de tela ou GPU sobrecarregada: executar 02-TESTAR-RTX.cmd.
   Abre janela Chrome privada e isolada, sem usar abas normais ou Bridge real.
   O teste sintetico usa 1920x1080 nativo, palco completo, sem QA de baixa carga.
   Aguarde as seis amostras (30 s cada mais inicializacao). Nao minimizar a janela.
   Resultado: aceite-rtx/production-acceptance.json. So PASS se todos os
   limites de FPS, p95 e comparacao baseline passarem. Nao e teste musical real.
3. Com VirtualDJ tocando e o Bridge candidato 0.17.1 confirmado,
   executar 03-OBSERVAR-BRIDGE.cmd. So observa HTTP local; nao mexe nos controles.
   Acione filtro, loop, FX e transicao entre decks naturalmente para medir.
   Campo nao acionado sera inconclusivo, nao uma falha.
   Resultado: bridge-aceite.json, sem nomes de musicas ou audio bruto.
   Testar visualmente tambem a correspondencia de laser/LED em musica real.

A pasta bridge-candidate tem fonte exata de teste. Nao possui inicializador
automatico. Nao encerra/substitui o Bridge em uso; caso a versao esteja
diferente, combine o teste isolado antes. A fonte le FESTIVAL_NO_UPDATE=1
e FESTIVAL_BRIDGE_PORT para sessao de teste; o site usa 5001 fixo.
A RTX e VirtualDJ reais continuam pendentes. Nao publique sem os aceites.
""").encode("utf-8")
    # Byte-level manifest for the whole transport, including scripts (not a signature).
    contents["bundle_sha256.json"]=(json.dumps({k:{"bytes":len(v),"sha256":digest(v)} for k,v in sorted(contents.items())},indent=2)+"\n").encode()
    a.out.parent.mkdir(parents=True,exist_ok=True)
    if a.out.exists():raise FileExistsError(f"Choose a new output file: {a.out}")
    with zipfile.ZipFile(a.out,"x") as z:
        for name,data in sorted(contents.items()):add(z,name,data)
    with zipfile.ZipFile(a.out) as z:
        assert z.testzip() is None
        assert set(z.namelist())==set(contents)
        for name,data in contents.items():
            if digest(z.read(name))!=digest(data):raise ValueError(f"ZIP mismatch {name}")
    print(json.dumps({"path":str(a.out),"sha256":digest(a.out.read_bytes()),"bytes":a.out.stat().st_size,
                      "files":len(contents),"candidate_files":len(c),"baseline_files":len(b)},indent=2))
if __name__=="__main__":main()
