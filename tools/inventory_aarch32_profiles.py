#!/usr/bin/env python3
"""Hash-check pinned official Arm manuals and count instruction-family headings.

Development-only tool. Manuals and extracted indexes stay in gitignored refs/.
Requires PyMuPDF (import fitz) for PDF bookmarks; fetching uses only stdlib.
Counts are named manual sections, never architectural encoding coverage counts.
"""
import argparse
import hashlib
import json
import re
import urllib.request
from pathlib import Path

SOURCES = [
    dict(key='v4-v6', revision='DDI0100I', date='2005-07',
         uid='5f8dacc8f86e16515cdb865a',
         sha256='c441eb7f981f3beb5ad901716808cd54d86e9b41aa68b42a2ce9701831b0b7ea',
         sections=['A4.1.', 'A7.1.', 'C4.1.']),
    dict(key='v6m', revision='DDI0419E', date='2018-07-02',
         uid='5f8ff05ef86e16515cdbf826',
         sha256='7a61a708b40748219991145090ad7dd8ee41474ff89f4e45219a32f5ea93632f',
         sections=['A6.7.', 'B4.2.']),
    dict(key='v7m', revision='DDI0403E.b', date='2014-12-02',
         uid='5f8fef3af86e16515cdbf816',
         sha256='2d4af213859ed4650066b28937e3fc7a62974e521d0ff6df965bb3766d171f2c',
         sections=['A7.7.', 'B5.2.']),
    dict(key='v7ar', revision='DDI0406C.b', date='2012-07-24',
         uid='5f8dc043f86e16515cdbbc92',
         sha256='6e9a92622187c84ef1ea0e1aedfa5ce897e10562fca64e95c9a721b09af01099',
         sections=['A8.8.', 'B9.3.', 'A9.3.']),
    dict(key='v8m', revision='DDI0553B.s', date='2022-04-01',
         uid='62501530caabfd7b3c13e9d2',
         sha256='8252cbe135e65d9dafe715e590223221e6e2c894250225786f6c3b5436440313',
         sections=['C2.4.']),
    dict(key='v8r', revision='DDI0568A.b', date='2017-03-31',
         uid='5fad51cbca04df4095c1c905',
         fetch_url='https://kib.kiev.ua/x86docs/ARM/ARMARMv8/DDI0568A_b_armv8_r_supplement.pdf',
         sha256='320367c6ec4c13949fde2153862580d9915510a92410e23652b1fd103f26a0a0',
         sections=['D2.1.', 'D2.2.']),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fetch', action='store_true', help='Download missing pinned official PDFs.')
    args = parser.parse_args()
    import fitz
    reports = []
    for source in SOURCES:
        url = 'https://documentation-service.arm.com/static/' + source['uid']
        path = Path('refs/profile_' + source['key'] + '.pdf')
        if not path.exists() and args.fetch:
            with urllib.request.urlopen(source.get('fetch_url', url), timeout=30) as response:
                payload = response.read()
            if hashlib.sha256(payload).hexdigest() != source['sha256']:
                raise ValueError(f'changed source: {url}')
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(payload)
        payload = path.read_bytes()
        if hashlib.sha256(payload).hexdigest() != source['sha256']:
            raise ValueError(f'cached hash mismatch: {path}')
        pdf = fitz.open(stream=payload, filetype='pdf')
        toc = pdf.get_toc()
        sections = {}
        for prefix in source['sections']:
            entries = [dict(section=title.split()[0], title=title, page=page)
                       for _, title, page in toc
                       if re.match(re.escape(prefix) + r'\d+\s', title)
                       and not title.endswith('General notes')]
            sections[prefix] = dict(count=len(entries), entries=entries)
        report = dict(source, url=url, pages=len(pdf), sections=sections,
                      count_unit='Instruction-family specification headings; not encoding variants',
                      license='Arm proprietary manual; no BSD redistribution grant assumed')
        reports.append(report)
        print(source['revision'], ' '.join(f'{p}={s["count"]}' for p, s in sections.items()))
    reports.append(dict(key='v8r-newer-reference', revision='DDI0568A.c', date='2020-05-11',
                        url='https://documentation-service.arm.com/static/5fb68421ca04df4095c1cc35',
                        status='Official indexed edition found; byte download returned HTTP 404',
                        sha256=None, encoding_count=None,
                        next_action='Obtain this edition or a newer official revision and hash-pin Part D plus the A-profile baseline.'))
    Path('refs/aarch32_profile_sources.json').write_text(json.dumps(reports, indent=2) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
