#!/usr/bin/env python3
"""Inventory Arm's BSD-licensed AARCHMRS A32/T32 encoding descriptions.

No runtime or build dependency. Input stays in gitignored refs/. This script
does not assume that an encoding mask proves decoding or semantic support.
"""

import argparse
import collections
import hashlib
import json
import re
from pathlib import Path


SOURCE_URL = (
    "https://developer.arm.com/-/cdn-downloads/permalink/"
    "Exploration-Tools-OS-Machine-Readable-Data/AARCHMRS_BSD/"
    "AARCHMRS_OPENSOURCE_A_profile_FAT-2026-03.tar.gz"
)
MIRROR_URL = (
    "https://kernel.googlesource.com/pub/scm/linux/kernel/git/maz/AARCHMRS/"
    "+/47b5446cf08ef6a46c86147c7deb0d56caf99d93/Instructions.json"
)
ARM_LICENSE = """Copyright (c) 2010-2026 Arm Limited or its affiliates. All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software without
   specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
"""


def mask_and_value(encoding):
    """Return fixed bits only; retain the source conditions separately."""
    width = encoding["width"]
    mask = value = 0
    for item in encoding["values"]:
        span = item["range"]
        bits = item["value"]["value"].strip("'")
        if len(bits) != span["width"] or set(bits) - set("01x"):
            raise ValueError(f"unsupported encoding field: {item}")
        for index, bit in enumerate(reversed(bits)):
            if bit in "01":
                position = span["start"] + index
                if position >= width:
                    raise ValueError("bit outside instruction")
                bitmask = 1 << position
                if mask & bitmask and bool(value & bitmask) != (bit == "1"):
                    raise ValueError("contradictory fixed bits")
                mask |= bitmask
                if bit == "1":
                    value |= bitmask
    return mask, value


def inventory(data):
    records, aliases, groups = [], [], []

    def walk(node, instruction_set, path, conditions, parent=None):
        kind = node["_type"]
        name = node["name"]
        condition = node.get("condition")
        inherited = conditions + ([condition] if condition else [])
        if kind == "Instruction.Instruction":
            encoding = node["encoding"]
            mask, value = mask_and_value(encoding)
            record = {
                "instruction_set": instruction_set,
                "encoding_id": name,
                "operation_id": node["operation_id"],
                "width": encoding["width"],
                "groups": path,
                "mask": f"0x{mask:08x}",
                "value": f"0x{value:08x}",
                "conditions": inherited,
                "fields": encoding["values"],
                "assembly": node.get("assembly"),
                "preferred": node.get("preferred"),
                "assertions": node.get("assertions"),
                "decode": node.get("decode"),
                "status": "unverified",
            }
            records.append(record)
            parent = name
        elif kind == "Instruction.InstructionAlias":
            aliases.append({
                "instruction_set": instruction_set,
                "encoding_id": parent,
                "alias_id": name,
                "operation_id": node["operation_id"],
                "conditions": inherited,
                "preferred": node.get("preferred"),
                "assembly": node.get("assembly"),
                "status": "unverified",
            })
        elif kind == "Instruction.InstructionGroup":
            groups.append({"instruction_set": instruction_set,
                           "path": path + [name], "condition": condition})
        elif kind != "Instruction.InstructionSet":
            raise ValueError(f"unhandled instruction node type {kind}")
        child_path = path + [name] if kind.endswith("Group") else path
        for child in node.get("children", []):
            walk(child, instruction_set, child_path, inherited, parent)

    for instruction_set in data["instructions"]:
        if instruction_set["name"] in ("A32", "T32"):
            walk(instruction_set, instruction_set["name"], [], [])
    keys = [(r["instruction_set"], r["encoding_id"]) for r in records]
    if len(keys) != len(set(keys)):
        raise ValueError("duplicate encoding IDs")
    return records, aliases, groups


def markdown(data, records, aliases, source_hash):
    version = data["_meta"]["version"]
    counts = collections.Counter((r["instruction_set"], r["width"]) for r in records)
    operations = collections.defaultdict(lambda: collections.defaultdict(list))
    for record in records:
        operations[record["operation_id"]][record["instruction_set"]].append(record["encoding_id"])
    rows = [
        "# AArch32 coverage inventory",
        "",
        "Full support remains an open implementation goal. This inventory defines the",
        "architectural denominator; an entry here does not claim decoder coverage.",
        "",
        "## Pinned source and license",
        "",
        f"Arm AARCHMRS `{version['ref']}`, build `{version['build']}`, schema `{version['schema']}`.",
        f"Original [Arm download]({SOURCE_URL}); [byte-preserving transport mirror]({MIRROR_URL}).",
        "The original Arm Developer CDN returned HTTP 403 in this development environment.",
        "The mirror retains Arm's embedded metadata and BSD 3-clause notice.",
        f"Instructions.json SHA-256: `{source_hash}`.",
        "",
        "Generated encoding identifiers below are derived from the BSD package. Its full",
        "notice is retained at the end of this document. Generated runtime tables must",
        "retain that notice in source and binary distribution materials. Arm's separate",
        "proprietary XML and PDF packages do not acquire the BSD package's license.",
        "",
        "Fetch the hash-checked source with `python tools/fetch_aarch32_specs.py`",
        "(add `--all` for Features.json and Registers.json), then reproduce with",
        "`python tools/inventory_aarch32.py refs/Instructions.json`.",
        "The JSON result in `refs/aarch32_inventory.json` retains each encoding's width,",
        "mask, value, field layout, assembly description, inherited conditions, aliases,",
        "and group path. Definition-only inventory statuses are `unverified`; the",
        "representative witness audit below records current implementation evidence.",
        "",
        "## Architecture scope",
        "",
        "The pinned package describes A-profile AArch32 A32 and T32, including deprecated",
        "forms present in that release, scalar VFP, Advanced SIMD/NEON, DSP, crypto,",
        "coprocessor and privileged instructions. T32 contains both Thumb instruction",
        "widths. It is not a complete R-profile or M-profile specification.",
        "",
        "The full-support goal also needs a separately pinned R-profile/M-profile inventory:",
        "Armv7-R and Armv8-R AArch32; Armv6-M, Armv7-M/Armv7E-M, Armv8-M and Armv8.1-M",
        "including Security, low-overhead loops, scalar FP and MVE/Helium. Historical",
        "Armv4T/Armv5TE/Armv6 Thumb BL/BLX and removed instructions need an explicitly",
        "versioned compatibility inventory. A-profile data alone cannot establish those gates.",
        "",
        "Feature admission must follow architectural version/profile and feature constraints",
        "from the manuals and Features.json; opcode mask acceptance is insufficient.",
        "The BSD instruction data omits operation pseudocode and some descriptive content.",
        "Its JSON schema and the pinned release may contain known architectural errata.",
        "",
        "| Instruction set | Width | Architectural encoding variants |",
        "|-|-|-|",
    ]
    for (instruction_set, width), count in sorted(counts.items()):
        rows.append(f"| {instruction_set} | {width} | {count} |")
    rows.extend([
        "",
        f"Total: {len(records)} encoding variants, {len(aliases)} aliases, {len(operations)} operation IDs.",
        "Variants include address-mode and type specializations; aliases do not add distinct opcodes.",
        "These are source-inventory counts, not verified implementation coverage percentages.",
        "",
        "## Completion gates",
        "",
        "1. Account for every encoding and preferred alias in a pinned per-profile manifest.",
        "   Mark each with implementation and independent validation evidence; no `unverified`",
        "   entry or unclassified source row may remain for a claimed supported profile.",
        "2. Decode every allocated form into typed operands, exact size, PC behavior, conditions,",
        "   flags, writeback, signedness, scalar/vector types, lanes, lists and system fields.",
        "   Distinguish unallocated/reserved, feature-disabled and constrained-unpredictable",
        "   forms using documented admission policies. Test invalid neighboring patterns.",
        "3. Format with architectural aliases and disambiguating width/type suffixes; validate",
        "   decode/format/assemble bytes with independent LLVM and GNU tools where supported.",
        "   Oracle omissions require architectural fixtures rather than skipping the gate.",
        "4. Provide semantic encoding and operand edits for all operand classes and forms.",
        "   Decode/encode must preserve bytes; changed operands must produce the requested",
        "   instruction or a precise error. Handle branch ranges, IT state and endian modes.",
        "5. Provide profile/version/feature options, register-access analysis, flags, memory",
        "   access widths and flow metadata with tests for implicit and banked state.",
        "6. Expose complete typed operands, edits, semantic encoding, features and analysis",
        "   through stable C and C++ APIs; test allocation ownership and ABI compatibility.",
        "7. Exhaust narrow Thumb words by profile and IT placement; exercise wide encodings",
        "   with field-boundary, reserved-bit and randomized differential cases. Keep the",
        "   allocation-free/no_std core, MSRV and bare-metal builds verified.",
        "",
        "## Every A-profile operation and encoding variant",
        "",
        "Every A32/T32 `Instruction.Instruction` node from the pinned source appears once",
        "below. The machine-readable inventory additionally lists all aliases and conditions.",
        "",
        "| Operation ID | A32 encoding IDs | T32 encoding IDs |",
        "|-|-|-|",
    ])
    for operation, variants in sorted(operations.items()):
        cells = [", ".join(f"`{name}`" for name in sorted(variants.get(isa, []))) or "—"
                 for isa in ("A32", "T32")]
        rows.append(f"| `{operation}` | {cells[0]} | {cells[1]} |")
    rows.extend(["", "## Arm BSD 3-clause notice", "", "```text", ARM_LICENSE.rstrip(), "```", ""])
    return "\n".join(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--json-output", type=Path, default=Path("refs/aarch32_inventory.json"))
    parser.add_argument("--markdown-output", type=Path, default=Path("docs/AARCH32_COVERAGE.md"))
    args = parser.parse_args()
    raw = args.source.read_bytes()
    data = json.loads(raw)
    if "BSD 3-clause" not in data["_meta"]["license"]["info"]:
        raise ValueError("input is not the BSD-licensed package; do not redistribute generated data")
    records, aliases, groups = inventory(data)
    if not records or {r["instruction_set"] for r in records} != {"A32", "T32"}:
        raise ValueError("input lacks complete A32/T32 instruction trees")
    source_hash = hashlib.sha256(raw).hexdigest()
    result = {"source_meta": data["_meta"], "source_sha256": source_hash,
              "license": ARM_LICENSE, "encodings": records, "aliases": aliases, "groups": groups}
    for path in (args.json_output, args.markdown_output):
        path.parent.mkdir(parents=True, exist_ok=True)
    args.json_output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    args.markdown_output.write_text(markdown(data, records, aliases, source_hash), encoding="utf-8")
    print(json.dumps({"encodings": len(records), "aliases": len(aliases),
                      "groups": len(groups), "source_sha256": source_hash}))


if __name__ == "__main__":
    main()
