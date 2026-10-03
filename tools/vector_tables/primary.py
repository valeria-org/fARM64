import json,pathlib,subprocess,re,itertools,collections,os
P=pathlib.Path(os.environ["FARM64_VECTOR_CACHE"])
ROOT=pathlib.Path(os.environ["FARM64_VECTOR_ROOT"])
j=json.load(open(ROOT/'refs/aarch32_vector_inventory.json'))
SKIP={'cond','Vd','Vn','Vm','D','N','M','Rn','Rm','Rt','Rt2'}
words={}; count=collections.Counter()
for row in j:
 if row['instruction_set']!='A32': continue
 mask=int(row['mask'],16); value=int(row['value'],16); rm=0
 for f in row['fields']:
  if f.get('name') in SKIP:
   rm|=((1<<f['range']['width'])-1)<<f['range']['start']
 var=(~mask&~rm)&0xffffffff
 bits=[b for b in range(32) if var>>b&1]
 count[len(bits)]+=1
 if len(bits)>16:print('Too many',row['encoding_id'],len(bits));continue
 if mask&0xf0000000==0: value|=0xe0000000
 for n in range(1<<len(bits)):
  w=value|sum(((n>>k)&1)<<b for k,b in enumerate(bits));words[w]=row['encoding_id']
print('Candidates',len(words),'counts',count,flush=True)
args=[os.environ.get('FARM64_VECTOR_LLVM','llvm-mc'),'--disassemble','--triple=arm','--mattr=+neon,+vfp4,+fullfp16,+fp16fml,+dotprod,+i8mm,+bf16,+crypto,+v8.6a','--show-encoding']
result={}
items=list(words)
for start in range(0,len(items),10000):
 chunk=items[start:start+10000]
 source='\n'.join(' '.join(f'0x{x:02x}' for x in w.to_bytes(4,'little')) for w in chunk)
 r=subprocess.run(args,input=source,text=True,capture_output=True)
 for line in r.stdout.splitlines():
  m=re.search(r'encoding: \[([^]]+)\]',line)
  if m:
   b=bytes(int(x.strip(),16) for x in m[1].split(','));w=int.from_bytes(b,'little')
   result[w]=(line.split('@')[0].strip(),words[w])
 print('Processed',start+len(chunk),'valid',len(result),flush=True)
json.dump([[w,*v] for w,v in result.items()],open(P/'primary_valid.json','w'))
print('Mnemonics',sorted(set(x[0].split('.')[0].split()[0] for x in result.values())))
