import pathlib,json,os,collections
from common import parse
P=pathlib.Path(os.environ["FARM64_VECTOR_CACHE"])
ROOT=pathlib.Path(os.environ["FARM64_VECTOR_ROOT"])
DATA=json.load(open(P/'primary_valid.json'))
J=json.load(open(P/'maps.json'));G=J['groups'];T=J['templates'];MAP=[{tuple(k):v for k,v in x} for x in J['maps']];TMAP=[{tuple(k):v for k,v in x} for x in J['thumbmaps']];TR={int(k):v for k,v in J['thumbrows'].items()};D=DATA
byword={w:k for k,(w,s,e) in enumerate(D)}
def fmap(m):
 if not m:return 0
 assert [b for b,p in m]==list(range(len(m))),m
 return (len(m)<<25)|sum(p<<(b*5) for b,p in m)
def element(name,suf,oi):
 ss=suf.lstrip('.').split('.') if suf else ['']
 e=ss[0] if oi==0 else ss[-1]
 if e and e[0].isdigit():e='i'+e
 widen=['vabal','vabdl','vaddl','vaddw','vsubl','vsubw','vmlal','vmlsl','vmull','vqdmlal','vqdmlsl','vqdmull','vshll','vmovl']
 narrow=['vaddhn','vraddhn','vsubhn','vrsubhn','vmovn','vqmovn','vqmovun','vshrn','vrshrn','vqshrn','vqshrun','vqrshrn','vqrshrun']
 if oi==0 and e and e[0] in 'isu' and e[1:].isdigit():
  bits=int(e[1:]);bits=bits*2 if name in widen else bits//2 if name in narrow else bits
  e=('u' if name=='vqmovun' else e[0])+str(bits)
 if oi==0 and name in ['vdot','vsdot','vudot','vsudot','vusdot','vmmla','vsmmla','vummla','vusmmla']:e=('u' if name in ['vudot','vummla'] else 's')+'32'
 if oi==0 and name in ['vfmal','vfmsl']:e='f32'
 return 'BF16' if e=='bf16' else e.upper() if e else 'None'
def lanes(cls,e,scalar):
 bits=0 if e=='None' else int(e[2:] if e=='BF16' else e[1:])
 if scalar or cls=='s' or not bits:return 1
 return dict(s=32,d=64,q=128)[cls]//bits
shapes=[];rows=[[],[]];arglayout={};errors=[];validgroup={}
for gi,(name,suf,ops) in enumerate(T):
 valid=[x for x in G[gi] if byword[x[0]] in TR]
 if not valid:continue
 m=MAP[gi];tm=TMAP[gi];spec=[];argfields=[];regmask=0;trmask=0;scalar=valid[0][0]>>24 in [0xec,0xed,0xee,0xfe]
 for oi,o in enumerate(ops):
  k=o['kind'];nm=m.get((oi,'n'),[]);tnm=tm.get((oi,'n'),[]);offset=o.get('n',0)
  if not nm and k=='reg':
   # Implicit second register in a paired move or destructive conversion.
   previous=oi-1;nm=m.get((previous,'n'),[]);tnm=tm.get((previous,'n'),[])
  mapn=fmap(nm);maptn=fmap(tnm);regmask|=sum(1<<p for _,p in nm);trmask|=sum(1<<p for _,p in tnm)
  if mapn!=maptn:errors.append((name+suf,oi,mapn,maptn))
  def arg(field):
   ix=len(argfields);argfields.append((oi,field));return ix
  cls=dict(r=0,s=1,d=2,q=3).get(o.get('cls','r'),0);e=element(name,suf,oi) if cls else 'None';ln=lanes(o.get('cls','r'),e,scalar) if cls else 0
  if k=='reg':spec.append(f'Op::Reg({cls},0x{mapn:08x},{offset},{str(o["wb"]).lower()},E::{e},{ln})')
  elif k=='lane':spec.append(f'Op::Lane({cls},0x{mapn:08x},E::{e},{ln},{arg("lane")})')
  elif k=='list':
   ca=arg('count');la=arg('lane') if o['lane'] is not None else 255
   spec.append(f'Op::List({cls},0x{mapn:08x},E::{e},{ln},{o["stride"]},{str(o["all"]).lower()},{ca},{la})')
  elif k=='mem':
   ix=fmap(m.get((oi,'index'),[]));tix=fmap(tm.get((oi,'index'),[]));regmask|=sum(1<<p for _,p in m.get((oi,'index'),[]));trmask|=sum(1<<p for _,p in tm.get((oi,'index'),[]))
   da=255 if o['vector'] else arg('disp');spec.append(f'Op::Mem(0x{mapn:08x},0x{ix:08x},{str(o["index"] is not None).lower()},{o["align"]},{str(o["wb"]).lower()},{str(o["vector"]).lower()},{da})')
  elif k in ['imm','float']:
   a=arg('value');ik=2 if k=='float' else 1 if suf=='.i64' else 0;spec.append(f'Op::Imm({ik},{a})')
  elif k=='system':spec.append('Op::System(Sys::'+{'apsr_nzcv':'ApsrNzcv'}.get(o['name'],o['name'].capitalize())+')')
 assert len(argfields)<=3,(name,suf,ops,argfields)
 sid=len(shapes);validgroup[gi]=sid;arglayout[sid]=argfields
 shapes.append((name,suf,spec,regmask,trmask))
 for w,s,eid in valid:
  _,_,actual=parse(s);args=[(actual[oi][field] or 0)&0xffffffffffffffff for oi,field in argfields];args+=[0]*(3-len(args))
  armkey=w&~regmask
  if w>>28!=15:armkey&=0x0fffffff
  rows[0].append((armkey,sid,args))
  tw=TR[byword[w]];rows[1].append((tw&~trmask,sid,args))
print('Shapes',len(shapes),'Rows',*[len(x) for x in rows],'different maps',errors[:5],len(errors))
for rs in rows:
 rs.sort(key=lambda x:x[0])
 counts=collections.Counter(x[0] for x in rs);print('Duplicate normalized words',sum(n-1 for n in counts.values() if n>1))

# Keep the official Arm allocation class alongside each semantic shape.
primary=json.load(open(ROOT/'refs/aarch32_vector_inventory.json'))
byid={x['encoding_id']:x for x in primary}
flags={}
for gi,sid in validgroup.items():
    origins=[byid[e]['groups'] for w,s,e in G[gi]]
    flags[sid]=any('advsimddp' in g or 'advsimdls' in g or g[-1] in ['simd3reg_sameext','simd_dotprod','floatdpmac','movsimdgp'] for g in origins)
lines=['#[rustfmt::skip]','static SHAPES:&[Shape]=&[']
for sid,(name,suf,ops,mask,tmask) in enumerate(shapes):
    lines.append(f'Shape{{advanced:{str(flags[sid]).lower()},mnemonic:M::{name.capitalize()},suffix:"{suf}",ops:&[{",".join(ops)}],masks:[0x{mask:08x},0x{tmask:08x}]}},')
lines.append('];')
(P/'shapes.rs').write_text('\n'.join(lines)+'\n')
json.dump({'rows':rows,'shapes':[(x[0],x[1]) for x in shapes]},open(P/'emitted.json','w'))
