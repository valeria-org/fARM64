"""Infer every operand register bit by independent power-of-two LLVM probes."""
import json,pathlib,os,collections
from common import parse,key,render,assemble
P=pathlib.Path(os.environ["FARM64_VECTOR_CACHE"])
ROOT=pathlib.Path(os.environ["FARM64_VECTOR_ROOT"])
DATA=json.load(open(P/'primary_valid.json'))
groups=collections.defaultdict(list)
for w,s,e in DATA: groups[key(s)].append((w,s,e))
allgroups=list(groups.values())
probe=[];jobs=[];templates=[]
for gi,g in enumerate(allgroups):
 # Choose shortest register list to allow all high register bits.
 row=min(g,key=lambda x:len(x[1]));name,suf,ops=parse(row[1]);templates.append((name,suf,ops));
 paired=[]; pair_offset=1
 if name=='vmov' and len(ops)==4:
  ss=[k for k,o in enumerate(ops) if o.get('cls')=='s']
  if len(ss)==2 and ops[ss[1]]['n']==ops[ss[0]]['n']+1:paired=ss
 if name=='vcvt' and row[0]>>28==14 and len(ops)==3 and ops[2]['kind']=='imm' and ops[0]['cls']==ops[1]['cls']:
  paired=[0,1];pair_offset=0
 for oi,o in enumerate(ops):
  fields=[]
  if o['kind'] in ['reg','lane','list','mem']:fields.append('n')
  if o['kind']=='mem' and o['index'] is not None:fields.append('index')
  if paired and oi==paired[1]:continue
  for field in fields:
   maxbit=4 if o.get('cls','r') in ['d','s'] else 3
   for b in range(maxbit+1):
    pp=[x.copy() for x in ops];pp[oi][field]=1<<b
    if paired and oi==paired[0]:pp[paired[1]]['n']=(1<<b)+pair_offset
    probe.append(render(name,suf,pp));jobs.append((gi,oi,field,b))
print('Probes',len(probe),flush=True)
pr=assemble(probe);thumbpr=assemble(probe,True)
probe_maps=[{} for _ in allgroups];thumb_maps=[{} for _ in allgroups];badmap=[]
for ji,job in enumerate(jobs):
 gi,oi,field,b=job;w0=min(allgroups[gi],key=lambda x:len(x[1]))[0]
 if ji in pr:
  diff=pr[ji]^w0
  if diff and diff&(diff-1)==0:probe_maps[gi].setdefault((oi,field),[]).append((b,diff.bit_length()-1))
  else:badmap.append((probe[ji],hex(diff)))
 if ji in thumbpr:thumb_maps[gi].setdefault((oi,field),[]).append((b,thumbpr[ji]))
print('Probe valid',len(pr),'thumb',len(thumbpr),'badmaps',badmap[:10],len(badmap),flush=True)
# Reassemble every fixture in Thumb state; also establishes probe baselines.
thumbrows=assemble([s for w,s,e in DATA],True)
thumbbaseline={}
for gi,g in enumerate(allgroups):
 row=min(g,key=lambda x:len(x[1]));di=next(k for k,x in enumerate(DATA) if x==list(row))
 if di in thumbrows:thumbbaseline[gi]=thumbrows[di]
for gi,m in enumerate(thumb_maps):
 for key,values in list(m.items()):
  mapped=[]
  for b,w in values:
   diff=w^thumbbaseline.get(gi,w)
   if diff and diff&(diff-1)==0:mapped.append((b,diff.bit_length()-1))
  m[key]=mapped
json.dump({'probes':probe,'jobs':jobs,'groups':allgroups,'templates':templates,'maps':[[[list(k),v] for k,v in m.items()] for m in probe_maps], 'thumbmaps':[[[list(k),v] for k,v in m.items()] for m in thumb_maps], 'thumbrows':thumbrows,'thumbbaseline':thumbbaseline},open(P/'maps.json','w'))
print('Thumb rows',len(thumbrows),flush=True)
