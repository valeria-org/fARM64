#!/usr/bin/env python3
"""Extract MVE diagram geometry from the hash-pinned Arm DDI0553B.s manual.

Results are local review aids in refs/, not redistributable generated tables.
Every bitmap retains page/cell provenance. Decode restrictions remain ASL text
requiring architectural review; a fixed mask alone never establishes legality.
"""
import collections
import argparse
import hashlib
import json
import re
from pathlib import Path

import fitz

PDF = Path('refs/profile_v8m.pdf')
SHA256 = '8252cbe135e65d9dafe715e590223221e6e2c894250225786f6c3b5436440313'


def extract(all_profiles=False):
    assert hashlib.sha256(PDF.read_bytes()).hexdigest() == SHA256
    pdf = fitz.open(PDF)
    families = [(page, title) for _, title, page in pdf.get_toc()
                if re.match(r'C2\.4\.\d+\s', title)]
    descriptions = {}
    for first, title in families:
        text = pdf[first - 1].get_text()
        description = re.split(r'\nT\d+\n', text, maxsplit=1)[0]
        descriptions[title] = ' '.join(description.split())
    rows, unresolved = [], []
    for page_number in range(families[0][0] - 1, families[-1][0] + 1):
        page = pdf[page_number]
        words = page.get_text('words')
        lines = collections.defaultdict(list)
        for word in words:
            lines[round(word[1], 1)].append(word)
        headers = []
        for y, line in lines.items():
            ordered = sorted(line, key=lambda w: w[0])
            labels = [w[4] for w in ordered]
            if labels in ([str(n) for n in range(15, -1, -1)] * 2,
                          [str(n) for n in range(31, -1, -1)],
                          [str(n) for n in range(15, -1, -1)]):
                headers.append((y, ordered))
        for y, header in headers:
            before = page.get_textbox(fitz.Rect(100, max(0, y - 65), 565, y))
            family = next(title for first, title in reversed(families) if first <= page_number + 1)
            variant_matches = re.findall(r'\bT\d+\b', before)
            variant = variant_matches[-1] if variant_matches else '?'
            centers = [(w[0] + w[2]) / 2 for w in header]
            width = len(centers)
            drawings = []
            for drawing in page.get_drawings():
                for kind, *items in drawing['items']:
                    if kind == 're':
                        rect = items[0]
                        if y + 5 < rect.y0 < y + 24 and rect.height < 25:
                            drawings.append(rect)
            if not drawings:
                unresolved.append(dict(family=family, page=page_number + 1, variant=variant, reason='No rectangular encoding cells'))
                continue
            row_y = min(r.y0 for r in drawings)
            cells = sorted((r for r in drawings if abs(r.y0 - row_y) < 0.5), key=lambda r: r.x0)
            mask = value = seen = 0
            fields, cell_records = [], []
            for rect in cells:
                positions = [width - 1 - index for index, x in enumerate(centers) if rect.x0 - 0.3 < x < rect.x1 + 0.3]
                if not positions:
                    continue
                inside = sorted((w for w in words if rect.x0 <= (w[0] + w[2]) / 2 <= rect.x1
                                 and rect.y0 <= (w[1] + w[3]) / 2 <= rect.y1), key=lambda w: w[0])
                text = ' '.join(w[4] for w in inside)
                cell_records.append(dict(text=text, bits=positions))
                for bit in positions:
                    assert not seen & (1 << bit), (family, variant, bit)
                    seen |= 1 << bit
                if len(inside) == len(positions) and all(re.fullmatch(r'\(?[01]\)?', w[4]) for w in inside):
                    for bit, word in zip(positions, inside):
                        mask |= 1 << bit
                        if '1' in word[4]:
                            value |= 1 << bit
                else:
                    fields.append(dict(name=text, start=min(positions), width=len(positions), bits=positions))
            if seen != (1 << width) - 1:
                unresolved.append(dict(family=family, page=page_number + 1, variant=variant,
                                       reason=f'Incomplete rectangle geometry: {seen:08x}', cells=cell_records))
                continue
            bottom = max(r.y1 for r in cells)
            next_header = min((hy for hy, _ in headers if hy > y), default=page.rect.height - 45)
            detail = page.get_textbox(fitz.Rect(100, bottom + 5, 565, next_header - 20))
            # Decode restrictions often continue on the next page. The final
            # diagram on a page must retain them before any later variant.
            if not any(hy > y for hy, _ in headers):
                next_family = next((first - 1 for first, title in families
                                    if first - 1 > page_number and title != family), len(pdf))
                continuation = page_number + 1
                while not re.search(r'Assembler symbols|Operation for all encodings', detail) and continuation < next_family:
                    following = pdf[continuation]
                    following_lines = collections.defaultdict(list)
                    for word in following.get_text('words'):
                        following_lines[round(word[1], 1)].append(word)
                    diagram_y = []
                    for line_y, line in following_lines.items():
                        labels = [w[4] for w in sorted(line, key=lambda w: w[0])]
                        if labels in ([str(n) for n in range(15, -1, -1)] * 2,
                                      [str(n) for n in range(31, -1, -1)],
                                      [str(n) for n in range(15, -1, -1)]):
                            diagram_y.append(line_y)
                    limit = min(diagram_y) - 20 if diagram_y else following.rect.height - 45
                    extra = following.get_textbox(fitz.Rect(100, 40, 565, limit))
                    extra = re.split(r'(?m)^T\d+\s*$', extra, maxsplit=1)[0]
                    detail += '\n' + extra
                    continuation += 1
                    if not extra.strip():
                        break
                    if diagram_y:
                        break
            cde = 'CDE' in before or family.split()[1].startswith(('CX', 'VCX'))
            mve = 'MVE' in before or re.search(r'(?:ExtType_Mve|HaveMve)', detail)
            if not all_profiles and not mve and not cde:
                continue
            feature = ('CustomDataprocExtension' if cde
                       else 'MveOrFp' if 'ExtType_MveOr' in detail
                       else 'Mve' if mve else 'OtherProfileInstruction')
            description = descriptions[family]
            vpt = (False if 'not VPT compatible' in description else
                   True if 'VPT compatible' in description else None)
            it = (False if 'not permitted in an IT block' in description else
                  True if 'permitted in an IT block' in description else None)
            assembly = re.findall(r'^([A-Z][A-Z0-9]*[<{][^\n]*)', detail, re.MULTILINE)
            rows.append(dict(id=f'{family.split()[0]}.{variant}.p{page_number+1}.y{round(row_y)}',
                             family=family, variant=variant, page=page_number+1,
                             width=width,
                             architecture=before.strip(), mask=f'0x{mask:08x}', value=f'0x{value:08x}',
                             fields=fields, cells=cell_records, assembly=assembly,
                             feature_class=feature, vpt_compatible=vpt, it_compatible=it,
                             family_description=description,
                             decode_text=detail, status='geometry_extracted_constraints_unreviewed'))
    represented = {r['family'] for r in rows}
    return dict(source_sha256=SHA256, source_revision='DDI0553B.s', count=len(rows),
                family_count=len(represented),
                width_counts=dict(collections.Counter(r['width'] for r in rows)),
                feature_counts=dict(collections.Counter(r['feature_class'] for r in rows)),
                missing_families=[title for _, title in families if title not in represented],
                unresolved_count=len(unresolved), encodings=rows, unresolved=unresolved,
                warning='Proprietary Arm PDF review cache. No redistribution grant inferred; source constraints require review.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--all', action='store_true', help='Extract every M-profile diagram, including narrow and nonvector forms.')
    args = parser.parse_args()
    manifest = extract(args.all)
    output = 'refs/m_profile_diagram_inventory.json' if args.all else 'refs/mve_diagram_inventory.json'
    Path(output).write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')
    print(manifest['count'], 'diagrams extracted;', manifest['unresolved_count'], 'unresolved geometries')
    print(dict(collections.Counter(r['feature_class'] for r in manifest['encodings'])))
