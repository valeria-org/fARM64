#!/usr/bin/env python3
"""Extract DDI0100I diagram geometry into a local proprietary review cache.

The source hash and page/cell coordinates are retained. Numeric diagram masks
do not establish legality: addressing-mode fields and textual constraints must
also be checked. Equivalent ARM illustrations in Thumb chapters are excluded.
No Arm manual text or generated inventory is redistributed by this script.
"""
import collections
import hashlib
import json
import re
from pathlib import Path

import fitz

SHA256 = 'c441eb7f981f3beb5ad901716808cd54d86e9b41aa68b42a2ce9701831b0b7ea'
PDF = Path('refs/profile_v4-v6.pdf')


def extract():
    assert hashlib.sha256(PDF.read_bytes()).hexdigest() == SHA256
    pdf = fitz.open(PDF)
    families = [(page, title) for _, title, page in pdf.get_toc()
                if re.match(r'(A4\.1|A7\.1|C4\.1)\.\d+\s', title)
                and not title.endswith('General notes')]
    rows, unresolved = [], []
    for family_index, (first, family) in enumerate(families):
        next_page = families[family_index+1][0] if family_index+1 < len(families) else 1043
        # These three chapters are not contiguous in the PDF.
        end = min(next_page, {'A4': 436, 'A7': 642, 'C4': 1043}[family[:2]])
        for page_number in range(first-1, end-1):
            page = pdf[page_number]
            words = page.get_text('words')
            lines = collections.defaultdict(list)
            for word in words:
                lines[round(word[1], 1)].append(word)
            for y, line in lines.items():
                header = sorted(line, key=lambda w: w[0])
                labels = [w[4] for w in header]
                if len(labels) < 4 or labels[0] not in ('31', '15') or labels[-1] != '0':
                    continue
                if not all(x.isdigit() for x in labels):
                    continue
                width = int(labels[0])+1
                if family.startswith('A7') and width != 16:
                    continue
                drawings = page.get_drawings()
                horizontal = [d['rect'] for d in drawings
                              if 5 < d['rect'].y0-y < 15
                              and d['rect'].height < 2 and d['rect'].width > 200]
                if not horizontal:
                    unresolved.append(dict(family=family, page=page_number+1,
                                           reason='No encoding border found', y=y))
                    continue
                border = max(horizontal, key=lambda r: r.width)
                left, right = border.x0+.5, border.x1-.5
                pitch = (right-left)/width
                boundaries = [left, right]
                bottom = border.y0+30
                for d in drawings:
                    r = d['rect']
                    if abs(r.y0-border.y0) < 2 and r.height > 20 and r.width < 2:
                        boundaries.append((r.x0+r.x1)/2)
                        bottom = max(bottom, r.y1)
                boundaries = sorted(set(round(x, 1) for x in boundaries))
                mask = value = assigned = 0
                fields, cells = [], []
                content = [w for w in words if border.y0+2 < w[1] < bottom-3
                           and left-1 < (w[0]+w[2])/2 < right+1]
                for word in content:
                    x = (word[0]+word[2])/2
                    token = word[4]
                    if re.fullmatch(r'\(?[01]\)?', token):
                        bit = width-1-min(width-1, max(0, int((x-left)/pitch)))
                        assigned |= 1 << bit
                        mask |= 1 << bit
                        value |= int(token.strip('()')) << bit
                        cells.append(dict(text=token, bits=[bit]))
                    else:
                        lo = max(b for b in boundaries if b <= x)
                        hi = min(b for b in boundaries if b >= x)
                        a, b = round((lo-left)/pitch), round((hi-left)/pitch)
                        bits = list(range(width-1-a, width-1-b, -1))
                        if not bits:
                            continue
                        if token in ('SBZ', 'SBO'):
                            for bit in bits:
                                mask |= 1 << bit
                                value |= int(token == 'SBO') << bit
                        else:
                            fields.append(dict(name=token, start=min(bits), width=len(bits), bits=bits))
                        assigned |= sum(1 << bit for bit in bits)
                        cells.append(dict(text=token, bits=bits))
                if assigned != (1 << width)-1:
                    unresolved.append(dict(family=family, page=page_number+1, y=y,
                                           reason=f'Incomplete diagram: {assigned:x}', cells=cells))
                    continue
                # Keep source notes only in the ignored local review cache.
                family_text = '\n'.join(pdf[n].get_text() for n in range(first-1, end-1))
                rows.append(dict(id=f'{family.split()[0]}.p{page_number+1}.y{round(y)}',
                                 family=family, page=page_number+1, width=width,
                                 instruction_set='T16' if family.startswith('A7') else 'A32',
                                 mask=f'0x{mask:08x}', value=f'0x{value:08x}',
                                 fields=fields, cells=cells, source_text=family_text,
                                 status='geometry_extracted_constraints_unreviewed'))
    represented = {r['family'] for r in rows}
    return dict(source_revision='DDI0100I', source_sha256=SHA256,
                heading_count=len(families), diagram_count=len(rows),
                represented_heading_count=len(represented),
                width_counts=dict(collections.Counter(r['width'] for r in rows)),
                missing_families=[title for _, title in families if title not in represented],
                unresolved=unresolved, encodings=rows,
                warning='Local proprietary review cache; diagrams do not prove legality or exhaustive field coverage.')


if __name__ == '__main__':
    result = extract()
    Path('refs/legacy_diagram_inventory.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(result['diagram_count'], 'diagrams;', result['represented_heading_count'], '/', result['heading_count'], 'headings')
    print('Missing:', result['missing_families'])
    print('Unresolved:', len(result['unresolved']))
