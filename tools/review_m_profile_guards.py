#!/usr/bin/env python3
"""Classify source guards outside generated static checks without hiding gaps."""
import collections
import json
from pathlib import Path


def classify(condition, row):
    if condition == '!HaveMve()':
        return ('extension_admission_covered',
                'mve::required_features + every_explicit_primary_mve_requirement_is_gated (22 source rows)')
    if condition == "mask != '10'":
        return ('conditional_feature_covered',
                'profile_guard::required_features requires MMain for non-10 MSR masks; baseline and GE tests')
    if condition == '!HasArchVersion(Armv8p1)':
        if row['feature_class'] == 'Mve':
            return ('revision_implied_by_extension', 'MVE requires Armv8.1-M; Feature::Mve is checked')
        return ('revision_selection_not_modelled',
                'CLRM/CSEL/CSINC/CSINV/CSNEG are supported in the revision union; no per-revision decoder option')
    if 'IsSecure()' in condition:
        return ('execution_security_context_not_modelled',
                'Instruction bits are supported; current security state is not a DecoderOptions input')
    if 'VFPSmallRegisterBank()' in condition:
        return ('fp_bank_configuration_not_modelled',
                'Decoder admits the legal bank-size union; D16/large-bank selection is not a DecoderOptions input')
    return ('unreviewed_static_guard', 'Requires explicit handler evidence or a generated legality check')


def main():
    source = json.loads(Path('refs/m_profile_diagram_inventory.json').read_text())
    rows = {r['id']: r for r in source['encodings']}
    review = json.loads(Path('refs/m_profile_guard_review.json').read_text())
    counts = collections.Counter()
    for item in review['review']:
        for guard in item['unsupported']:
            kind, evidence = classify(guard['condition'], rows[item['id']])
            guard.update(review_category=kind, evidence=evidence)
            counts[kind] += 1
    review['review_categories'] = dict(counts)
    review['static_guards_remaining'] = counts['unreviewed_static_guard']
    Path('refs/m_profile_guard_review.json').write_text(json.dumps(review, indent=2)+'\n')
    print(dict(counts))


if __name__ == '__main__':
    main()
