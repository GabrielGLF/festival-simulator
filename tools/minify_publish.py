#!/usr/bin/env python3
"""Gera tools/publish-min-<nome>.rs: copia enxugada p/ publicar via
conector (argv limitado). Remove comentarios e colapsa whitespace
com tokenizer que respeita strings/raw strings/char literals.
Validar com cargo check trocando src/ pelas copias antes de publicar.
Uso: python3 tools/minify_publish.py main light crowd blackhole drones music post
"""
import re
import sys


def tokenize(src):
    toks = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if c.isspace():
            i += 1
            continue
        if src.startswith('//', i):
            j = src.find('\n', i)
            i = n if j < 0 else j
            continue
        if src.startswith('/*', i):
            depth = 1
            i += 2
            while i < n and depth:
                if src.startswith('/*', i):
                    depth += 1
                    i += 2
                elif src.startswith('*/', i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
            continue
        m = re.match(r'(?:r|br)(#+)"', src[i:])
        if m:
            end = '"' + m.group(1)
            j = src.find(end, i + m.end())
            j = n if j < 0 else j + len(end)
            toks.append(src[i:j])
            i = j
            continue
        if c == '"' or (c == 'b' and i + 1 < n and src[i + 1] == '"'):
            j = i + 1 if c == '"' else i + 2
            while j < n:
                if src[j] == '\\':
                    j += 2
                    continue
                if src[j] == '"':
                    j += 1
                    break
                j += 1
            toks.append(src[i:j])
            i = j
            continue
        if c == "'":
            m = re.match(r"'(?:\\.|[^'\\])'", src[i:])
            if m:
                toks.append(m.group(0))
                i += m.end()
                continue
            toks.append(c)
            i += 1
            continue
        if c.isalnum() or c == '_':
            j = i
            while j < n and (src[j].isalnum() or src[j] == '_'):
                j += 1
            if j < n and src[j] == '.' and j + 1 < n and src[j + 1].isdigit():
                j += 1
                while j < n and (src[j].isalnum() or src[j] == '_'):
                    j += 1
            toks.append(src[i:j])
            i = j
            continue
        for op in ['::', '->', '=>', '==', '!=', '<=', '>=', '&&', '||',
                   '<<=', '>>=', '<<', '>>', '+=', '-=', '*=', '/=', '%=',
                   '..=', '..']:
            if src.startswith(op, i):
                toks.append(op)
                i += len(op)
                break
        else:
            toks.append(c)
            i += 1
    return toks


def join(toks):
    out = []
    for t in toks:
        if out:
            a, b = out[-1][-1], t[0]
            if (a.isalnum() or a in '_"') and (b.isalnum() or b == '_' or b == '"'):
                out.append(' ')
            elif a == b and a in '+-<>&|':
                out.append(' ')
            elif a == '<' and b == '-':
                out.append(' ')
            elif a == '/' and b in '/*':
                out.append(' ')
        out.append(t)
    return ''.join(out) + '\n'


for name in sys.argv[1:]:
    src = open(f'src/{name}.rs').read()
    m = join(tokenize(src))
    open(f'tools/publish-min-{name}.rs', 'w').write(m)
    print(name, len(src), '->', len(m))
