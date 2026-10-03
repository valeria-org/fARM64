#!/usr/bin/env python3
"""Reproduce factual M-profile MVE-or-FP masks from DDI0553B.s.

Run generate_aarch32_mve.py first to fetch/hash-check the pinned official PDF,
then extract_mve_diagrams.py for the full primary inventory. Use --check in CI.
"""
import argparse
import hashlib
import json
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check',action='store_true')
    args=parser.parse_args()
    assert hashlib.sha256((ROOT/'refs/profile_v8m.pdf').read_bytes()).hexdigest() == \
        '8252cbe135e65d9dafe715e590223221e6e2c894250225786f6c3b5436440313', 'primary manual hash mismatch'
    inventory=json.loads((ROOT/'refs/m_profile_diagram_inventory.json').read_text())
    lines=['#[rustfmt::skip]','const ROWS: &[(u32,u32,Rule)] = &[']
    rules={'C2.4.393':'LaneToVector','C2.4.402':'LaneToCore','C2.4.397':'ScalarMove',
           'C2.4.364':'System','C2.4.406':'System','C2.4.407':'System','C2.4.484':'System'}
    rows=[r for r in inventory['encodings'] if r['feature_class']=='MveOrFp']
    assert len(rows)==22
    for row in sorted(rows,key=lambda r:-int(r['mask'],0).bit_count()):
        family=row['family'].split()[0]
        lines += [f'// {row["id"]}',f'({row["mask"]},{row["value"]},Rule::{rules.get(family,"Transfer")}),']
    lines += ['];']
    path=ROOT/'src/arm32/shared_fp.rs'
    original=path.read_text()
    start='// BEGIN GENERATED SHARED FP TABLES\n'
    end='// END GENERATED SHARED FP TABLES'
    before,after=original.split(start)
    _,after=after.split(end)
    generated=before+start+'\n'.join(lines)+'\n'+end+after
    if args.check:
        assert generated==original,'shared FP tables are stale'
    else:path.write_text(generated)
    print('Shared MVE-or-FP primary diagrams:',len(rows))
if __name__=='__main__':main()
