"""Parsing and independent LLVM assembly helpers for vector table generation."""
import re,struct,subprocess,os
def splitops(s):
 out=[];part='';depth=0
 for c in s:
  if c in '[{':depth+=1
  if c in ']}':depth-=1
  if c==',' and depth==0:out.append(part.strip());part=''
  else:part+=c
 if part.strip():out.append(part.strip())
 return out
def reg(s):
 m=re.fullmatch(r'([rsdq])(\d+)(!?)',s)
 if m:return m[1],int(m[2]),bool(m[3])
 if s in ['sp','lr','pc']:return 'r',['sp','lr','pc'].index(s)+13,False
 raise ValueError(s)
def parse(s):
 head,tail=s.split(None,1);name=head.split('.')[0];suf=head[len(name):]
 operands=[]
 for token in splitops(tail):
  if token.startswith('{'):
   rs=splitops(token[1:-1]); lm=re.search(r'\[(\d*)\]',rs[0]);lane=int(lm[1]) if lm and lm[1] else None;alllane=bool(lm and not lm[1]);clean=[re.sub(r'\[.*?\]','',r) for r in rs]; cr=[reg(r) for r in clean]
   operands.append(dict(kind='list',cls=cr[0][0],n=cr[0][1],count=len(cr),stride=cr[1][1]-cr[0][1] if len(cr)>1 else 1,lane=lane,all=alllane))
  elif token.startswith('['):
   wb=token.endswith('!');inner=token[1:token.rindex(']')];a=splitops(inner);bn,*al=a[0].split(':');base=reg(bn)[1];alignment=int(al[0]) if al else 0;disp=int(a[1].lstrip('#'),0) if len(a)>1 else 0
   operands.append(dict(kind='mem',n=base,align=alignment,disp=disp,wb=wb,index=None,vector=name in ['vld1','vld2','vld3','vld4','vst1','vst2','vst3','vst4']))
  elif token.startswith('#'):
   t=token[1:]
   if any(x in t for x in '.e') and not t.startswith(('0x','-0x')):
    value=struct.unpack('<I',struct.pack('<f',float(t)))[0];operands.append(dict(kind='float',value=value))
   else:operands.append(dict(kind='imm',value=int(t,0)&0xffffffffffffffff))
  elif re.fullmatch(r'[sdq]\d+\[\d+\]',token):
   a,l=token[:-1].split('[');c,n,_=reg(a);operands.append(dict(kind='lane',cls=c,n=n,lane=int(l)))
  else:
   try:c,n,wb=reg(token);operands.append(dict(kind='reg',cls=c,n=n,wb=wb))
   except ValueError:operands.append(dict(kind='system',name=token))
 if name in ['vld1','vld2','vld3','vld4','vst1','vst2','vst3','vst4'] and operands[-1]['kind']=='reg' and operands[-2]['kind']=='mem':
  ix=operands.pop();operands[-1]['index']=ix['n'];operands[-1]['wb']=True
 return name,suf,operands
def key(s):
 name,suf,ops=parse(s)
 shape=[]
 for o in ops:
  d=o.copy()
  if d['kind']=='reg':d.pop('n')
  elif d['kind']=='lane':d.pop('n');d['lane']='arg'
  elif d['kind']=='list':d.pop('n');d['count']='arg';d['lane']='arg' if d['lane'] is not None else None
  elif d['kind']=='mem':d.pop('n');d['disp']='arg' if not d['vector'] else 0;d['index']='reg' if d['index'] is not None else None
  elif d['kind'] in ['imm','float']:d['value']='arg'
  shape.append(tuple(sorted(d.items())))
 return name,suf,tuple(shape)
def render(name,suf,ops):
 out=[]
 for o in ops:
  k=o['kind']
  if k=='reg':out.append(o['cls']+str(o['n'])+('!' if o['wb'] else ''))
  elif k=='lane':out.append(o['cls']+str(o['n'])+'['+str(o['lane'])+']')
  elif k=='list':out.append('{'+', '.join(o['cls']+str(o['n']+o['stride']*i)+('[]' if o['all'] else '['+str(o['lane'])+']' if o['lane'] is not None else '') for i in range(o['count']))+'}')
  elif k=='mem':
   a='r'+str(o['n'])+(':'+str(o['align']) if o['align'] else '')
   if o['disp']:a+=', #'+str(o['disp'])
   out.append('['+a+']'+('!' if o['wb'] and o['index'] is None else ''))
   if o['index'] is not None:out.append('r'+str(o['index']))
  elif k=='imm':out.append('#'+str(o['value']))
  elif k=='float':
   num=format(struct.unpack('<f',struct.pack('<I',o['value']))[0],'.9g');out.append('#'+num+('.0' if '.' not in num and 'e' not in num else ''))
  else:out.append(o['name'])
 return name+suf+' '+', '.join(out)
def assemble(lines,thumb=False):
 source='.syntax unified\n'+('.thumb\n' if thumb else '.arm\n')+'\n'+''.join(f'L{i}:\n{line}\n' for i,line in enumerate(lines))
 args=[os.environ.get('FARM64_VECTOR_LLVM','llvm-mc'),'--triple='+('thumb' if thumb else 'arm'),'--mattr=+neon,+vfp4,+fullfp16,+fp16fml,+dotprod,+i8mm,+bf16,+crypto,+v8.6a,+fpregs16,+aes,+sha2','--show-encoding']
 r=subprocess.run(args,input=source,text=True,capture_output=True)
 result={};idx=None
 for line in r.stdout.splitlines():
  m=re.match(r'L(\d+):',line)
  if m:idx=int(m[1])
  m=re.search(r'encoding: \[([^]]+)\]',line)
  if m:
   b=bytes(int(x.strip(),16) for x in m[1].split(','))
   w=(int.from_bytes(b[:2],'little')<<16)|int.from_bytes(b[2:],'little') if thumb else int.from_bytes(b,'little')
   result[idx]=w
 return result
