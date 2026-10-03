import pathlib,json,os
P=pathlib.Path(os.environ["FARM64_VECTOR_CACHE"])
ROOT=pathlib.Path(os.environ["FARM64_VECTOR_ROOT"])
s=(P/'shapes.rs').read_text()
f=pathlib.Path(os.environ['FARM64_VECTOR_OUTPUT'])
shapemasks=[]
import re
for line in s.splitlines():
 m=re.search(r'masks:\[0x([0-9a-f]+),0x([0-9a-f]+)\]',line)
 if m:shapemasks.append([int(x,16) for x in m.groups()])
lines=[s]
for isa,tag in enumerate(['ARM','THUMB']):
 cubes=json.load(open(P/(tag.lower()+'_cubes.json')));lines.append(f'#[rustfmt::skip]\nstatic {tag}_ROWS:&[Row]=&[')
 for w,sh,mask,terms,args in cubes:
  t=','.join('Term{bit:'+str(b)+',delta:['+','.join(f'0x{x:x}' for x in co)+']}' for b,co in terms)
  lines.append(f'Row{{word:0x{w:08x},shape:{sh},args:[0x{args[0]:x},0x{args[1]:x},0x{args[2]:x}],variable:0x{mask:08x},terms:&[{t}]}},')
 lines.append('];');masks=sorted({shapemasks[sh][isa]|mask for _,sh,mask,_,_ in cubes});lines.append(f'#[rustfmt::skip]\nstatic {tag}_MASKS:&[u32]=&[{",".join(f"0x{x:08x}" for x in masks)}];')
 enc=sorted(range(len(cubes)),key=lambda k:cubes[k][1]);lines.append(f'#[rustfmt::skip]\nstatic {tag}_ENCODE:&[u16]=&[')
 for start in range(0,len(enc),24):lines.append(','.join(map(str,enc[start:start+24]))+',')
 lines.append('];');print(tag,'cubes',len(cubes),'masks',len(masks))
primary=json.load(open(ROOT/'refs/aarch32_vector_inventory.json'))
for tag in ['A32','T32']:
    allocations=sorted({(int(row['mask'],16),int(row['value'],16)) for row in primary if row['instruction_set']==tag and int(row['value'],16)>>24 in [0xfc,0xfe]})
    lines.append('#[rustfmt::skip]\nstatic ALLOCATION_'+tag+':&[(u32,u32)]=&['+','.join(f'(0x{a:08x},0x{b:08x})' for a,b in allocations)+'];')
generated='\n'.join(lines)+'\n'
existing=f.read_text()
start=existing.index('// BEGIN GENERATED VECTOR TABLES')
end=existing.index('// END GENERATED VECTOR TABLES')
old=existing[start:end]
replacement='// BEGIN GENERATED VECTOR TABLES\n'+generated
if os.environ.get('FARM64_VECTOR_CHECK')=='1':
    if old!=replacement:raise SystemExit('vector tables differ; regenerate without --check')
else:f.write_text(existing[:start]+replacement+existing[end:])
print('bytes',f.stat().st_size)
