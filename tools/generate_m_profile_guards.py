#!/usr/bin/env python3
"""Generate factual allocation/register guards from hash-pinned M-profile diagrams.

Only complete, understood conditions become guards. Unsupported conditions are
review inventory, not silently certified. Generated output contains bit facts and
equivalent independent checks, never Arm's copyrighted pseudocode or descriptions.
"""
import collections
import json
import re
from pathlib import Path

SOURCE = Path('refs/m_profile_diagram_inventory.json')
SHA = '8252cbe135e65d9dafe715e590223221e6e2c894250225786f6c3b5436440313'


class Unsupported(ValueError):
    pass


class Parser:
    def __init__(self, text, names):
        token = r"'[01x]+'|\d+|[A-Za-z_]\w*|&&|\|\||==|!=|<=|>=|<<|>>|\.\.|[{}(),!:+\-*/<>\[\]]"
        self.tokens = re.findall(token, text)
        if re.sub(r'\s+', '', ''.join(self.tokens)) != re.sub(r'\s+', '', text):
            raise Unsupported(text)
        self.pos = 0
        self.names = names

    def peek(self):
        return self.tokens[self.pos] if self.pos < len(self.tokens) else ''

    def pop(self):
        if not self.peek():
            raise Unsupported('truncated')
        t = self.peek()
        self.pos += 1
        return t

    def expect(self, t):
        if self.pop() != t:
            raise Unsupported(t)

    def expression(self, level=0):
        if level == 0:
            a = self.expression(1)
            while self.peek() == '||':
                self.pop(); a = f'({a} || {self.expression(1)})'
            return a
        if level == 1:
            a = self.expression(2)
            while self.peek() == '&&':
                self.pop(); a = f'({a} && {self.expression(2)})'
            return a
        if level == 2:
            a = self.expression(3)
            op = self.peek()
            if op == 'IN':
                self.pop(); self.expect('{'); values = []
                while True:
                    if self.peek().startswith("'") and 'x' in self.peek():
                        pattern = self.pop().strip("'")
                        mask = int(pattern.replace('0', '1').replace('x', '0'), 2)
                        value = int(pattern.replace('x', '0'), 2)
                        values.append(f'({a} & {mask}) == {value}')
                    else:
                        value = self.expression(3)
                        if self.peek() == '..':
                            self.pop(); high = self.expression(3)
                            values.append(f'({a} >= {value} && {a} <= {high})')
                        else:
                            values.append(f'{a} == {value}')
                    if self.pop() == '}':
                        break
                return '('+' || '.join(values)+')'
            if op in ('==', '!=', '<', '>', '<=', '>='):
                self.pop()
                if self.peek().startswith("'") and 'x' in self.peek():
                    v = self.pop().strip("'")
                    mask = int(v.replace('0', '1').replace('x', '0'), 2)
                    value = int(v.replace('x', '0'), 2)
                    return f'(({a} & {mask}) {op} {value})'
                return f'({a} {op} {self.expression(3)})'
            return a
        if level == 3:
            a = self.expression(4)
            while self.peek() in ('+', '-', '*', '/', 'DIV', 'MOD', '<<', '>>'):
                op = self.pop(); op = {'DIV': '/', 'MOD': '%'}.get(op, op)
                a = f'({a} {op} {self.expression(4)})'
            return a
        if self.peek() == '!':
            self.pop(); return f'!({self.expression(4)})'
        t = self.pop()
        if t == 'if':
            condition = self.expression(); self.expect('then')
            yes = self.expression(); self.expect('else'); no = self.expression()
            a = f'(if {condition} {{ {yes} }} else {{ {no} }})'
        elif t == '(':
            a = self.expression(); self.expect(')')
        elif t.isdecimal():
            a = t
        elif t.startswith("'"):
            if 'x' in t:
                raise Unsupported(t)
            a = str(int(t.strip("'"), 2))
        elif t in ('TRUE', 'FALSE'):
            a = t.lower()
        elif t in ('InITBlock', 'LastInITBlock', 'InVPTBlock'):
            self.expect('('); self.expect(')')
            a = {'InITBlock': 'it', 'LastInITBlock': 'last', 'InVPTBlock': 'vpt'}[t]
        elif t in ('UInt', 'BitCount', 'IsZero'):
            self.expect('('); a = self.expression(); self.expect(')')
            if t == 'BitCount':
                a = f'({a}).count_ones()'
            elif t == 'IsZero':
                a = f'({a} == 0)'
        elif t in self.names:
            a = self.names[t]
        else:
            raise Unsupported(t)
        while self.peek() == ':':
            self.pop()
            right = self.pop()
            if right.startswith("'") and 'x' not in right:
                bits = right.strip("'")
                width, value = len(bits), str(int(bits, 2))
            elif right in self.names:
                value = self.names[right]
                masks = re.findall(r'& (\d+)\)', value)
                if not masks:
                    raise Unsupported(right)
                width = int(masks[-1]).bit_length()
            else:
                raise Unsupported(right)
            a = f'(({a} << {width}) | {value})'
        if self.peek() == '[':
            self.pop(); index = self.pop()
            if not index.isdecimal():
                if index not in self.names:
                    raise Unsupported(index)
                self.expect(']')
                return f'(({a} >> {self.names[index]}) & 1)'
            high = int(index)
            if self.pop() == ':':
                low = int(self.pop()); self.expect(']')
            else:
                low = high
            a = f'(({a} >> {low}) & {(1 << (high-low+1))-1})'
        return a

    def parse(self):
        result = self.expression()
        if self.peek():
            raise Unsupported(self.peek())
        return result


def derive(row):
    names = {re.match(r'\w+', f['name'])[0]: f"(((w >> {f['start']}) & {(1 << f['width'])-1}) as i64)"
             for f in row['fields'] if f['name']}
    if 'imm7' in names and any(not f['name'] and f['start'] == 0 and f['width'] == 1 for f in row['fields']):
        names.setdefault('imm1', '((w & 1) as i64)')
    if row['family'].endswith(' LDRD (literal)'):
        names.setdefault('P', '(((w >> 24) & 1) as i64)')
        names.setdefault('W', '(((w >> 21) & 1) as i64)')
    if 'DecodeImmShift(sr_type, imm3:imm2)' in row['decode_text']:
        names.setdefault('sr_type', '(((w >> 4) & 3) as i64)')
        names.setdefault('SRType_LSL', '0')
        names.setdefault('shift_t', names['sr_type'])
        names.setdefault('shift_n', '((((w >> 12) & 7) * 4 + ((w >> 6) & 3)) as i64)')
    if '(System Register)' in row['family']:
        names.setdefault('regh', '(((w >> 22) & 1) as i64)')
    # These fields are drawn with labels beneath a few baseline diagrams.
    if row['family'].endswith((' MOV (register)', ' ORR (register)')) and row['width'] == 32:
        names.setdefault('C', '(((w >> 15) & 1) as i64)')
        names.setdefault('sr_type', '(((w >> 4) & 3) as i64)')
        names.setdefault('SRType_LSL', '0')
        names.setdefault('shift_t', names['sr_type'])
        names.setdefault('shift_n', '((((w >> 12) & 7) * 4 + ((w >> 6) & 3)) as i64)')
    text = row['decode_text'].split('Assembler symbols', 1)[0]
    text = re.sub(r'(?m)^\s*\d+\s*$', '', text)
    text = ' '.join(text.split())
    decode = text.split('Decode for this encoding', 1)[-1]
    for name, expression in re.findall(r'\b(\w+)\s*=\s*([^;]+);', decode):
        if name not in names:
            try:
                names[name] = Parser(expression, names).parse()
            except Unsupported:
                pass
    predicates, unsupported = [], []
    # Cell annotations are allocation boundaries (for example B cond != 111x).
    for f in row['fields']:
        annotation = re.fullmatch(r'(\w+)\s*!=\s*([01x]+)', f['name'])
        if annotation:
            name, bits = annotation.groups()
            predicates.append(Parser(f"{name} == '{bits}'", names).parse())
    for condition, action in re.findall(
            r'\bif\s+((?:(?!\bif\b).)*?)\s+then\s+(UNPREDICTABLE|UNDEFINED|CONSTRAINED_UNPREDICTABLE)', decode):
        if re.search(r'Have\w+Ext\(|CheckDecodeFaults\(', condition):
            continue  # Extension admission is handled independently.
        if ' MSR (register)' in row['family'] and condition == "mask != '10'":
            unsupported.append({'condition': condition, 'action': action,
                                'context': 'HaveMainExt false branch; handled by typed system-register feature admission'})
            continue
        try:
            predicates.append(Parser(condition, names).parse())
        except Unsupported:
            unsupported.append({'condition': condition, 'action': action})
    redirects = []
    for condition in re.findall(r'\bif\s+((?:(?!\bif\b).)*?)\s+then\s+SEE\b', decode):
        try:
            redirects.append(Parser(condition, names).parse())
        except Unsupported:
            pass  # Dynamic coprocessor/feature routing retains explicit priority.
    row['_redirects'] = redirects
    if row['family'].endswith(' MOV (register)') and row['width'] == 32:
        # The two register guards belong to opposite branches of the no-shift
        # test. Applying both unconditionally rejects legal SP transfers.
        branch = "!setflags && (imm3:imm2:sr_type == '0000000')"
        yes = '(d == 15 || m == 15 || (d == 13 && m == 13))'
        no = '(d IN {13,15} || m IN {13,15})'
        try:
            y, n, selector = (Parser(t, names).parse() for t in (yes, no, branch))
            predicates = [p for p in predicates if p not in (y, n)]
            predicates.append(f'(({selector} && {y}) || (!({selector}) && {n}))')
        except Unsupported:
            unsupported.append({'condition': branch, 'action': 'conditional register branches unresolved'})
    features = []
    if re.search(r'if !HaveMainExt\(\) then UNDEFINED', decode) or 'Main Extension only' in row['architecture']:
        features.append('MMain')
    if 'HaveDSPExt()' in decode:
        features.append('Dsp')
    if 'HaveLOBExt()' in decode:
        features.append('LowOverheadBranch')
    return predicates, unsupported, features


def main():
    source = json.loads(SOURCE.read_text())
    assert source['source_sha256'] == SHA and source['count'] == 695
    rows = source['encodings']
    functions, guards, review = {}, [], []
    for row in rows:
        predicates, unsupported, features = derive(row)
        expression = ' || '.join(f'({p})' for p in predicates) or 'false'
        if expression not in functions:
            functions[expression] = len(functions)
        redirect = ' || '.join(f'({p})' for p in row['_redirects']) or 'false'
        if redirect not in functions:
            functions[redirect] = len(functions)
        f = '|'.join(f'1u64 << (Feature::{name} as u8)' for name in features) or '0'
        guards.append((row, functions[expression], functions[redirect], f))
        review.append({'id': row['id'], 'parsed_guard_count': len(predicates),
                       'unsupported': unsupported, 'required_features': features})
    output = ['//! Generated factual M-profile allocation/register legality checks.',
              '//! Regenerate: python tools/generate_m_profile_guards.py',
              f'//! Source SHA256: {SHA}',
              '#![allow(unused_parens, clippy::identity_op, clippy::double_parens, clippy::eq_op)]',
              'use super::{Feature, FeatureSet, Instruction};',
              'type Guard = fn(u32, bool, bool, bool) -> bool;',
              '#[derive(Clone, Copy)]',
              'struct Row { mask:u32, value:u32, width:usize, guard:Guard, redirect:Guard, features:u64, priority:u8 }']
    for expression, index in functions.items():
        bindings = ','.join(f'{name}: {ty}' if re.search(rf'\b{name}\b', expression) else f'_{name}: {ty}'
                            for name, ty in [('w', 'u32'), ('it', 'bool'), ('last', 'bool'), ('vpt', 'bool')])
        output.append(f'fn g{index}({bindings})->bool {{ {expression} }}')
    output += ['static ROWS: &[Row] = &[']
    for row, function, redirect, features in guards:
        # Alias diagrams inherit the canonical operation's legality, rather than
        # overriding its guards with a diagram lacking an independent decoder.
        priority = (4 if row['feature_class'] == 'CustomDataprocExtension' else
                    3 if row['feature_class'] == 'Mve' else
                    1 if 'equivalent to' in row['decode_text'] and 'Decode for this encoding' not in row['decode_text'] else 2)
        output.append(f'    Row{{mask:{row["mask"]},value:{row["value"]},width:{row["width"]//8},guard:g{function},redirect:g{redirect},features:{features},priority:{priority}}},')
    output += ['];', '''
pub(super) fn allows(w:u32,width:usize,it:bool,last:bool,vpt:bool)->bool {
    let mut specificity=0;let mut admitted=false;let mut found=false;
    for row in ROWS {
        if row.width!=width || w&row.mask!=row.value || (row.redirect)(w,it,last,vpt) {continue;}
        let bits=row.mask.count_ones()+u32::from(row.priority)*33;
        if !found || bits>specificity {specificity=bits;admitted=false;found=true;}
        if bits==specificity && !(row.guard)(w,it,last,vpt) {admitted=true;}
    }
    found && admitted
}
pub(super) fn required_features(i:&Instruction)->FeatureSet {
    if i.profile()!=super::Profile::Microcontroller {return FeatureSet::BASE;}
    let Ok(w)=i.encode() else {return FeatureSet::BASE;};
    let mut specificity=0;let mut features=u64::MAX;let mut found=false;
    for row in ROWS {
        if row.width!=i.len() || w&row.mask!=row.value || (row.guard)(w,i.in_it_block(),i.last_in_it(),i.vector_predicate()!=super::VectorPredicate::None) || (row.redirect)(w,i.in_it_block(),i.last_in_it(),i.vector_predicate()!=super::VectorPredicate::None) {continue;}
        let bits=row.mask.count_ones()+u32::from(row.priority)*33;
        if !found || bits>specificity {specificity=bits;features=row.features;found=true;}
        else if bits==specificity {features&=row.features;}
    }
    let mut required=FeatureSet::from_bits(if found {features}else{0});
    // Baseline MSR only admits mask=10; other legal masks require Mainline.
    if i.mnemonic()==super::Mnemonic::Msr && ((w>>10)&3)!=2 {
        required=required.with(Feature::MMain);
    }
    required
}
''']
    Path('src/arm32/profile_guard.rs').write_text('\n'.join(output))
    manifest = {'source_sha256': SHA, 'rows': len(rows),
                'parsed_guard_count': sum(r['parsed_guard_count'] for r in review),
                'unsupported_guard_count': sum(len(r['unsupported']) for r in review), 'review': review}
    Path('refs/m_profile_guard_review.json').write_text(json.dumps(manifest, indent=2)+'\n')
    print({k: v for k, v in manifest.items() if k != 'review'})


if __name__ == '__main__':
    main()
