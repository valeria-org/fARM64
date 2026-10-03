"""Independent primary-encoding and high-bank LLVM regression fixtures."""
import json,pathlib,os,re
from common import parse,assemble,render
P=pathlib.Path(os.environ["FARM64_VECTOR_CACHE"])
ROOT=pathlib.Path(os.environ["FARM64_VECTOR_ROOT"])
DATA=json.load(open(P/'primary_valid.json'))
m=json.load(open(P/'maps.json'));probe=m['probes'];jobs=m['jobs'];tr={int(k):v for k,v in m['thumbrows'].items()};d=DATA
allowed=[(k,*x) for k,x in enumerate(d) if k in tr and not any(o['kind']=='list' and o['cls']=='d' and o['count']>16 and x[1].startswith(('vldm','vstm')) for o in parse(x[1])[2])]
j=json.load(open(ROOT/'refs/aarch32_vector_inventory.json'))
fixtures=[]
for x in j:
 if x['instruction_set']!='A32':continue
 mask=int(x['mask'],16);value=int(x['value'],16);k,w,s,e=next(y for y in allowed if y[1]&mask==value);fixtures.append((w,tr[k],s))
# One high register perturbation for every operand shape.
enc=assemble(probe);tenc=assemble(probe,True);seen=set()
for k,w in enc.items():
 gi,oi,field,b=jobs[k]
 if gi in seen or k not in tenc:continue
 # Prefer the highest available bank bit of the first variable operand.
 candidates=[jj for jj,job in enumerate(jobs) if tuple(job[:3])==(gi,oi,field) and jj in enc and jj in tenc]
 best=max(candidates,key=lambda jj:jobs[jj][3]);seen.add(gi);fixtures.append((enc[best],tenc[best],probe[best]))
def normalized(s):
 s=re.sub(r'\s+',' ',s.strip());s=s.replace(', #-0]',']').replace(', #0]',']')
 # Arm's preferred VMOV register alias applies to Advanced SIMD VORR when
 # both source registers are identical. Preserve the semantic opcode tables.
 name,suffix,operands=parse(s)
 if name=='vorr' and len(operands)==3 and operands[1]==operands[2] and operands[1]['kind']=='reg' and operands[1]['cls'] in ['d','q']:
  s=render('vmov',suffix,operands[:2])
 def repl(match):
  token=match[1]
  if '.' in token or ('e' in token.lower() and not token.lower().startswith(('0x','-0x'))):return '#'+str(float(token))
  v=int(token,0);return '#'+('-0x'+format(-v,'x') if v<0 else '0x'+format(v,'x'))
 return re.sub(r'#(-?(?:0x[0-9a-fA-F]+|[0-9]+(?:\.[0-9]*)?(?:e[+-]?[0-9]+)?))',repl,s)
file=ROOT/'tests/aarch32_vector.rs'
code=''
for a,t,s in fixtures:code+=f'(0x{a:08x},0x{t:08x},{json.dumps(normalized(s))}),\n'
code+='];\n'
existing=file.read_text();start=existing.index('// BEGIN GENERATED VECTOR FIXTURES');end=existing.index('// END GENERATED VECTOR FIXTURES')
replacement='// BEGIN GENERATED VECTOR FIXTURES\n#[rustfmt::skip]\nstatic FIXTURES:&[(u32,u32,&str)]=&[\n'+code
if os.environ.get('FARM64_VECTOR_CHECK')=='1':
    if existing[start:end]!=replacement:raise SystemExit('vector fixtures differ; regenerate without --check')
else:file.write_text(existing[:start]+replacement+existing[end:])
print('Independent fixtures',len(fixtures))
