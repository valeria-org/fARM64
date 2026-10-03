import json,pathlib,collections,os
P=pathlib.Path(os.environ["FARM64_VECTOR_CACHE"])
ROOT=pathlib.Path(os.environ["FARM64_VECTOR_ROOT"])
J=json.load(open(P/'emitted.json'));rows=J['rows'];shapes=J['shapes']
modes=[7 if name in ['vmov','vmvn','vorr','vbic'] else 0 for name,suf in shapes]
# A bit with identical semantics is safely canonicalized to its zero encoding.
for isa,rs in enumerate(rows):
 unique={(w,s,tuple(args)) for w,s,args in rs}
 cubes={(w,s,0,(),tuple(args)) for w,s,args in unique}
 for iteration in range(5):
  before=len(cubes)
  for bit in range(32):
   grouped=collections.defaultdict(dict)
   for w,s,mask,terms,args in cubes:grouped[(s,mask,terms)][w]=args
   result=set()
   for (s,mask,terms),data in grouped.items():
    consumed=set()
    for w,args in sorted(data.items()):
     if w in consumed:continue
     if not (w>>bit&1) and not(mask>>bit&1) and (w|(1<<bit)) in data:
      hi=w|(1<<bit);ha=data[hi];co=tuple((a^b) if modes[s]>>i&1 else (b-a)&0xffffffffffffffff for i,(a,b) in enumerate(zip(args,ha)))
      nt=tuple(sorted(terms+((bit,co),)));result.add((w,s,mask|(1<<bit),nt,args));consumed.add(hi)
     else:result.add((w,s,mask,terms,args))
   cubes=result
  print('ISA',isa,'iteration',iteration,'cubes',len(cubes),flush=True)
  if len(cubes)==before:break
 cubes=sorted(cubes,key=lambda x:x[0]);json.dump(cubes,open(P/('arm_cubes.json' if isa==0 else 'thumb_cubes.json'),'w'))
