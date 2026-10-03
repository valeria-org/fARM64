#!/usr/bin/env python3
"""Reproduce the Arm A32/T32 VFP, Advanced SIMD and crypto parameter tables.

Run from the crate root with Python 3.10+ and LLVM 21 in PATH:
    python tools/fetch_aarch32_specs.py
    python tools/generate_aarch32_vector.py --fixtures
    cargo test --lib arm32::vector
    cargo test --test aarch32_vector

Use --check to verify generated portions without changing tracked sources.
The Arm input is pinned by its SHA-256 and mirror commit in fetch_aarch32_specs.py;
the original authoritative download URL is recorded in inventory_aarch32.py.
The generated source retains Arm's BSD notice. LLVM is an independent oracle,
never a runtime/build dependency. Runtime decoder/encoder logic and handwritten
regressions stay outside the generated markers and are preserved.

Stages enumerate every nonregister parameter combination admitted by Arm's
fixed masks; LLVM disassembles these words, then independently assembles each
semantic form and every power-of-two register perturbation in both ISAs.
Numeric parameter enumerations are merged into exact affine/XOR cubes whose
union contains precisely the enumerated inputs. A32/T32 SIMD share operand
layouts; runtime maps T32 U/I bit 28 to A32 bit 24 for raw decode, avoiding
canonical-immediate aliases that LLVM assembly can otherwise collapse.
Fixture spelling follows the Arm-preferred VMOV alias for VORR whose two
source registers are identical; generated semantic opcode tables keep VORR.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from fetch_aarch32_specs import HASHES
from inventory_aarch32 import inventory, SOURCE_URL, MIRROR_URL


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--llvm-mc', default='llvm-mc')
    parser.add_argument('--cache-dir', type=Path)
    parser.add_argument('--output', type=Path)
    parser.add_argument('--fixtures', action='store_true')
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    cache = (args.cache_dir or root/'refs/vector-generator').resolve()
    output = (args.output or root/'src/arm32/vector.rs').resolve()
    version = subprocess.run([args.llvm_mc, '--version'], check=True, capture_output=True, text=True).stdout
    match = re.search(r'version (\d+)', version)
    if not match or int(match[1]) != 21:
        raise RuntimeError('Pinned generator requires LLVM 21; pass --llvm-mc /path/to/llvm-mc21')
    source = root/'refs/Instructions.json'
    if not source.exists():
        subprocess.run([sys.executable, str(root/'tools/fetch_aarch32_specs.py'), '--output-dir', str(root/'refs')], check=True)
    source_hash = hashlib.sha256(source.read_bytes()).hexdigest()
    if source_hash != HASHES['Instructions.json']:
        raise RuntimeError('Arm source SHA-256 mismatch; use the pinned fetch_aarch32_specs.py input')
    data = json.loads(source.read_text(encoding='utf-8'))
    records = inventory(data)[0]
    vectors = [r for r in records if r['operation_id'].startswith(('V', 'AES', 'SHA1', 'SHA256'))]
    cache.mkdir(parents=True, exist_ok=True)
    (root/'refs/aarch32_vector_inventory.json').write_text(json.dumps(vectors, indent=2)+'\n')
    manifest = {'arm_download': SOURCE_URL, 'transport_mirror': MIRROR_URL,
                'arm_sha256': source_hash, 'arm_meta': data['_meta'],
                'llvm_version': version.splitlines()[0], 'vector_encodings': len(vectors)}
    (cache/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    env = os.environ.copy()
    env.update(FARM64_VECTOR_ROOT=str(root), FARM64_VECTOR_CACHE=str(cache),
               FARM64_VECTOR_LLVM=args.llvm_mc, FARM64_VECTOR_OUTPUT=str(output),
               FARM64_VECTOR_CHECK='1' if args.check else '0')
    stages = ['primary', 'mapping', 'shapes', 'compress', 'write']
    if args.fixtures:
        stages.append('fixtures')
    for stage in stages:
        subprocess.run([sys.executable, str(root/'tools/vector_tables'/f'{stage}.py')], env=env, check=True)
    print('Vector tables verified' if args.check else f'Generated {output}')


if __name__ == '__main__':
    main()
