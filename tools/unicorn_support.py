#!/usr/bin/env python3
"""Independent Unicorn capability probes and deterministic AArch32 setup.

Run: python tools/unicorn_support.py --output refs/unicorn-support.json
This module reports emulator outcomes, never silently skips a failing opcode.
An invalid-instruction result alone does not prove an instruction is invalid:
compare enabled/disabled access and the CPU model's advertised architecture.
Primary upstream source inspected at tag 2.1.4:
https://github.com/unicorn-engine/unicorn/blob/2.1.4/qemu/target/arm/cpu.c
https://github.com/unicorn-engine/unicorn/blob/2.1.4/qemu/target/arm/translate-vfp.inc.c
The Cortex-M33 model sets V8/M/M_MAIN/M_SECURITY/THUMB_DSP, not PACBTI:
https://github.com/unicorn-engine/unicorn/blob/2.1.4/qemu/target/arm/cpu.c#L1477-L1505
Arm specifies PACBTI as an optional Armv8.1-M extension; M33 is Armv8-M:
https://developer.arm.com/community/arm-community-blogs/b/architectures-and-processors-blog/posts/armv8-1-m-pointer-authentication-and-branch-target-identification-extension
https://support.arm.com/compute-ip/cortex-m33
"""
import argparse
from dataclasses import dataclass
import json
from pathlib import Path

import unicorn as u
from unicorn import arm_const as a

CODE = 0x1000
DATA = 0x20000

@dataclass(frozen=True)
class Model:
    name: str
    cpu: int
    thumb: bool
    profile: str

MODELS = [
    Model('cortex-a15-a32',a.UC_CPU_ARM_CORTEX_A15,False,'A'),
    Model('cortex-a15-thumb',a.UC_CPU_ARM_CORTEX_A15,True,'A'),
    Model('max-a32',a.UC_CPU_ARM_MAX,False,'A'),
    Model('max-thumb',a.UC_CPU_ARM_MAX,True,'A'),
    Model('cortex-r5f-a32',a.UC_CPU_ARM_CORTEX_R5F,False,'R'),
    Model('cortex-r5f-thumb',a.UC_CPU_ARM_CORTEX_R5F,True,'R'),
    Model('cortex-m0-thumb',a.UC_CPU_ARM_CORTEX_M0,True,'M'),
    Model('cortex-m3-thumb',a.UC_CPU_ARM_CORTEX_M3,True,'M'),
    Model('cortex-m4-thumb',a.UC_CPU_ARM_CORTEX_M4,True,'M'),
    Model('cortex-m7-thumb',a.UC_CPU_ARM_CORTEX_M7,True,'M'),
    Model('cortex-m33-thumb',a.UC_CPU_ARM_CORTEX_M33,True,'M'),
]

def encoding(word, thumb):
    if not thumb:
        return word.to_bytes(4,'little')
    if word <= 0xffff:
        return word.to_bytes(2,'little')
    return (word>>16).to_bytes(2,'little')+(word&0xffff).to_bytes(2,'little')

def create(model, fp_enabled=True):
    """Select the requested model before lazy CPU initialization.

    UC_MODE_MCLASS forces Cortex-M33 in Unicorn 2.1.4, overriding the requested
    Cortex-M7. Set THUMB and the explicit M CPU model instead; model features
    select M-profile execution. CPACR enables CP10/CP11 and FPEXC.EN enables
    A/R FP/SIMD. These A/R register aliases do not disable M-profile FP access
    in the installed engine: disabled/enabled scalar controls both execute.
    """
    engine=u.Uc(u.UC_ARCH_ARM,u.UC_MODE_THUMB if model.thumb else u.UC_MODE_ARM)
    engine.ctl_set_cpu_model(model.cpu)
    actual=engine.ctl_get_cpu_model()
    if actual != model.cpu:
        raise RuntimeError(f'CPU selection changed: requested {model.cpu}, actual {actual}')
    engine.mem_map(CODE,0x1000)
    engine.mem_map(DATA,0x10000)
    engine.reg_write(a.UC_ARM_REG_C1_C0_2,0x00f00000 if fp_enabled else 0)
    engine.reg_write(a.UC_ARM_REG_FPEXC,0x40000000 if fp_enabled else 0)
    engine.reg_write(a.UC_ARM_REG_FPSCR,0)
    for register in range(a.UC_ARM_REG_R0,a.UC_ARM_REG_R12+1):
        engine.reg_write(register,DATA+0x4000)
    engine.reg_write(a.UC_ARM_REG_SP,DATA+0x8000)
    engine.reg_write(a.UC_ARM_REG_LR,CODE+0x100)
    # Distinct deterministic values make arithmetic observably execute.
    for index in range(32):
        engine.reg_write(getattr(a,f'UC_ARM_REG_D{index}'),0x3ff000003f800000+index)
    return engine

def create_engine(mode):
    """Convenience entry point for the validation runner's ISA/profile modes."""
    names={'arm':'max-a32','thumb':'max-thumb','rarm':'cortex-r5f-a32',
           'rthumb':'cortex-r5f-thumb','mthumb':'cortex-m33-thumb'}
    if mode not in names:
        raise ValueError(f'unknown AArch32 validation mode: {mode}')
    model=next(model for model in MODELS if model.name==names[mode])
    return create(model),model.name

def probe(model, word, fp_enabled=True):
    engine=create(model,fp_enabled)
    data=encoding(word,model.thumb)
    engine.mem_write(CODE,data)
    watched=['R0','R1','R2','R3','R4','R5','R12','SP','LR','D0','D1','FPSCR','CPSR','PC']
    registers_before={name:engine.reg_read(getattr(a,'UC_ARM_REG_'+name)) for name in watched}
    observed=[]
    memory=[]
    engine.hook_add(u.UC_HOOK_CODE,lambda uc,address,size,user:observed.append((address,size)))
    engine.hook_add(u.UC_HOOK_MEM_READ|u.UC_HOOK_MEM_WRITE,
        lambda uc,access,address,size,value,user:memory.append(dict(
            access='read' if access==u.UC_MEM_READ else 'write', address=address, size=size)))
    result=dict(word=f'{word:08x}',bytes=data.hex(),fp_enabled=fp_enabled,
                cpu=engine.ctl_get_cpu_model(),cpacr=engine.reg_read(a.UC_ARM_REG_C1_C0_2),
                fpexc=engine.reg_read(a.UC_ARM_REG_FPEXC),before=registers_before)
    try:
        engine.emu_start(CODE|int(model.thumb),CODE+len(data),count=1)
        result.update(status='executed',error=None)
    except u.UcError as error:
        kinds={u.UC_ERR_INSN_INVALID:'invalid_instruction',u.UC_ERR_EXCEPTION:'cpu_exception',
               u.UC_ERR_READ_UNMAPPED:'unmapped_read',u.UC_ERR_WRITE_UNMAPPED:'unmapped_write',
               u.UC_ERR_FETCH_UNMAPPED:'unmapped_fetch',u.UC_ERR_READ_PROT:'protected_read',
               u.UC_ERR_WRITE_PROT:'protected_write',u.UC_ERR_FETCH_PROT:'protected_fetch'}
        result.update(status=kinds.get(error.errno,'other_error'),error=str(error),errno=error.errno)
    result['code_hooks']=observed
    result['memory_accesses']=memory
    result['after']={name:engine.reg_read(getattr(a,'UC_ARM_REG_'+name)) for name in watched}
    return result

# Named reference words from independently checked Arm/LLVM fixtures.
AR_PROBES = [
    ('integer',0xe2800001,0x3001),
    ('vfp-f32',0xee300a81,0xee300a81),
    ('vfp-f64',0xee300b01,0xee300b01),
    ('neon-i32',0xf2220844,0xef220844),
    ('aes',0xf3b00300,0xffb00300),
    ('fp16-arithmetic',0xeea00900,0xeea00900),
    ('fcma',0xfe800840,0xfe800840),
    ('jscvt',0xeeb90bc0,0xeeb90bc0),
    ('i8mm',0xfc200c40,0xfc200c40),
    ('bf16',0xfc000c40,0xfc000c40),
]
M_PROBES = [
    ('integer',0x3001),('vfp-f32',0xee300a81),('vfp-f64',0xee300b01),
    ('mve-i32',0xef220844),('mve-f32',0xef020d44),('mve-vpt',0xfe630f04),
    ('mve-vctp',0xf020e801),('mve-tail-loop',0xf00fe001),
    ('cde-core',0xee000000),('cde-vector',0xec200000),
    # Armv8.1-M VSCCLRM shares an older VLDM allocation. M33 is Armv8-M:
    # accepting this word and reading memory does not execute VSCCLRM.
    ('vscclrm-v8.1m',0xec9f0a04),
    # PACG/AUTG/BXAUT collide with older DSP allocations in this emulator.
    # PAC/AUT/PACBTI/BTI are legal compatible hints on a model without PACBTI;
    # successful retirement as NOP does not validate authentication or BTI.
    ('pacg-v8.1m',0xfb61f002),('autg-v8.1m',0xfb543f05),
    ('bxaut-v8.1m',0xfb510f12),('pac-hint',0xf3af801d),
    ('aut-hint',0xf3af802d),('pacbti-hint',0xf3af800d),('bti-hint',0xf3af800f),
]

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output',type=Path)
    args=parser.parse_args()
    report=dict(unicorn_version=u.__version__,unicorn_package=u.__file__,models={},
        interpretation=[
            'Invalid instruction and CPU exception are separate observed outcomes, not blanket invalid-encoding verdicts.',
            'M-profile FP access is not disabled by the A/R CPACR/FPEXC aliases in the installed engine.',
            'The R5F Thumb NEON reference is accepted although its A32 counterpart is rejected; Unicorn acceptance is not proof of model legality.',
            'Armv8.1-M VSCCLRM overlaps an older VLDM allocation: an Armv8-M M33 memory-read outcome is older-instruction execution, not VSCCLRM support.',
            'M33 has no Armv8.1-M PACBTI extension: PACG/AUTG/BXAUT may execute older DSP allocations; PAC/AUT/PACBTI/BTI may retire as compatible NOP hints. Neither outcome validates pointer authentication or branch-target protection.',
        ])
    for model in MODELS:
        probes=[(name,thumb if model.thumb else arm) for name,arm,thumb in AR_PROBES] if model.profile!='M' else M_PROBES
        entries={}
        for name,word in probes:
            entries[name]=[probe(model,word,enabled) for enabled in [False,True]]
        report['models'][model.name]=dict(cpu=model.cpu,profile=model.profile,probes=entries)
        summary={name:entries[name][1]['status'] for name,_ in probes}
        print(model.name,json.dumps(summary,sort_keys=True))
    # Independently expose the MCLASS override, rather than labelling M33 as M7.
    engine=u.Uc(u.UC_ARCH_ARM,u.UC_MODE_THUMB|u.UC_MODE_MCLASS)
    engine.ctl_set_cpu_model(a.UC_CPU_ARM_CORTEX_M7)
    report['mclass_override_probe']=dict(requested=a.UC_CPU_ARM_CORTEX_M7,actual=engine.ctl_get_cpu_model())
    if args.output:
        args.output.parent.mkdir(parents=True,exist_ok=True)
        args.output.write_text(json.dumps(report,indent=2)+'\n')
    else:print(json.dumps(report,indent=2))

if __name__=='__main__':main()
