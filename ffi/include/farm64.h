#ifndef FARM64_H
#define FARM64_H
#include <stddef.h>
#include <stdint.h>

#if defined(_WIN32) && defined(FARM64_SHARED)
#define FARM64_API __declspec(dllimport)
#else
#define FARM64_API
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct Farm64Decoder Farm64Decoder;
typedef struct Farm64Instruction Farm64Instruction;

enum farm64_mode { FARM64_A64 = 0, FARM64_A32 = 1, FARM64_THUMB = 2 };
enum farm64_byte_order { FARM64_LITTLE_ENDIAN = 0, FARM64_BIG_ENDIAN = 1 };
enum farm64_status {
    FARM64_OK = 0, FARM64_UNMATCHED = -2, FARM64_END = -5,
    FARM64_BAD_ARGUMENT = -10, FARM64_BUFFER_TOO_SMALL = -11,
    FARM64_UNSUPPORTED = -12, FARM64_BAD_OPERAND = -13
};
enum farm64_flow_control {
    FARM64_NEXT = 0, FARM64_BRANCH = 1, FARM64_CONDITIONAL_BRANCH = 2,
    FARM64_INDIRECT_BRANCH = 3, FARM64_CALL = 4, FARM64_INDIRECT_CALL = 5,
    FARM64_RETURN = 6, FARM64_EXCEPTION = 7
};

typedef struct Farm64Metadata {
    uint64_t ip, next_ip, branch_target;
    uint32_t word, mode, length, operand_count, flow_control, condition;
    uint32_t sets_flags, has_branch_target, invalid;
} Farm64Metadata;

enum farm64_operand_kind {
    FARM64_OP_NONE = 0, FARM64_OP_REGISTER = 1, FARM64_OP_UNSIGNED = 2,
    FARM64_OP_SIGNED = 3, FARM64_OP_FLOAT = 4, FARM64_OP_LABEL = 5,
    FARM64_OP_MEMORY = 6, FARM64_OP_REGISTER_LIST = 7, FARM64_OP_CONDITION = 8,
    FARM64_OP_OTHER = 9
};
enum farm64_operand_flags {
    FARM64_OP_WRITEBACK = 1, FARM64_OP_POST_INDEX = 2, FARM64_OP_SUBTRACT_INDEX = 4,
    FARM64_OP_ALL_LANES = 8, FARM64_OP_USER_BANK = 16, FARM64_OP_IMMEDIATE64 = 32,
    FARM64_OP_SPSR = 64
};
typedef struct Farm64Operand {
    uint64_t value;
    int64_t displacement;
    uint32_t kind, flags;
    uint8_t register_name[16], index_name[16], shift_name[8], extend_name[8];
    uint8_t shift_register_name[16], arrangement[8];
    uint32_t shift_amount, lane, predicate, register_mask;
} Farm64Operand;

/* The v1 structs/functions above retain their binary layouts. The additive
 * v2 API projects every AArch32 operand, including NEON/VFP and system data. */
enum farm64_operand_kind_v2 {
    FARM64_OP_COPROCESSOR = 10, FARM64_OP_COPROCESSOR_REGISTER = 11,
    FARM64_OP_COPROCESSOR_OPTION = 12, FARM64_OP_SYSTEM_REGISTER = 13,
    FARM64_OP_STATUS_REGISTER = 14, FARM64_OP_BARRIER = 15,
    FARM64_OP_INTERRUPT_MASK = 16, FARM64_OP_ENDIANNESS = 17,
    FARM64_OP_VECTOR_REGISTER = 18, FARM64_OP_VECTOR_LIST = 19,
    FARM64_OP_VECTOR_MEMORY = 20, FARM64_OP_USER_REGISTER_LIST = 21,
    /* MVE memory keeps GP/vector IDs, signed displacement, shift_amount,
     * memory_mode (0=post,1=pre), and flags bit0=writeback. */
    FARM64_OP_MVE_MEMORY = 22
};
enum farm64_profile { FARM64_APPLICATION = 0, FARM64_REALTIME = 1, FARM64_MICROCONTROLLER = 2 };
enum farm64_register_class {
    FARM64_REGISTER_GP = 0, FARM64_REGISTER_SCALAR_FLOAT = 1,
    FARM64_REGISTER_VECTOR = 2, FARM64_REGISTER_STATE = 3,
    FARM64_REGISTER_SYSTEM = 4, FARM64_REGISTER_ZERO = 5
};
/* Stable AArch32 IDs: GP=0..15 (SP=13,LR=14,PC=15), S=16..47,
 * D=48..79, Q=80..95. UINT32_MAX means absent. A64 v2 IDs are absent;
 * its existing name-based operand projection remains available. */
#define FARM64_R(n) ((uint32_t)(n))
#define FARM64_S(n) ((uint32_t)(16 + (n)))
#define FARM64_D(n) ((uint32_t)(48 + (n)))
#define FARM64_Q(n) ((uint32_t)(80 + (n)))
enum farm64_state_register { FARM64_CPSR = 96, FARM64_SPSR = 97, FARM64_FPSCR = 98, FARM64_FPEXC = 99,
    FARM64_VPR=100,FARM64_P0=101,FARM64_ZR=102 };
enum farm64_system_register {
    FARM64_SYS_CPSR=0, FARM64_SYS_SPSR=1, FARM64_SYS_APSR=2,
    FARM64_SYS_IAPSR=3, FARM64_SYS_EAPSR=4, FARM64_SYS_XPSR=5,
    FARM64_SYS_IPSR=6, FARM64_SYS_EPSR=7, FARM64_SYS_IEPSR=8,
    FARM64_SYS_MSP=9, FARM64_SYS_PSP=10, FARM64_SYS_PRIMASK=11,
    FARM64_SYS_BASEPRI=12, FARM64_SYS_BASEPRI_MAX=13, FARM64_SYS_FAULTMASK=14,
    FARM64_SYS_CONTROL=15, FARM64_SYS_FPSCR=16, FARM64_SYS_FPSID=17,
    FARM64_SYS_FPEXC=18, FARM64_SYS_MVFR0=19, FARM64_SYS_MVFR1=20,
    FARM64_SYS_MVFR2=21, FARM64_SYS_APSR_NZCV=22, FARM64_SYS_FPINST=23,
    FARM64_SYS_FPINST2=24
};
#define FARM64_SYS_BANKED(spsr,sysm) (UINT32_C(0x10000) | ((uint32_t)(spsr) << 8) | (uint32_t)(sysm))
#define FARM64_SYS_PAC_KEY(unprivileged,non_secure,index) (UINT32_C(0x20000) | ((uint32_t)(unprivileged) << 3) | ((uint32_t)(non_secure) << 2) | (uint32_t)(index))
enum farm64_m_system_register {
    FARM64_SYS_VPR=25,FARM64_SYS_P0=26,FARM64_SYS_MSPLIM=27,FARM64_SYS_PSPLIM=28,
    FARM64_SYS_MSP_NS=29,FARM64_SYS_PSP_NS=30,FARM64_SYS_MSPLIM_NS=31,FARM64_SYS_PSPLIM_NS=32,
    FARM64_SYS_PRIMASK_NS=33,FARM64_SYS_BASEPRI_NS=34,FARM64_SYS_FAULTMASK_NS=35,
    FARM64_SYS_CONTROL_NS=36,FARM64_SYS_SP_NS=37,FARM64_SYS_APSR_NZCVQ=38,
    FARM64_SYS_APSR_G=39,FARM64_SYS_APSR_NZCVQG=40,FARM64_SYS_IAPSR_NZCVQ=41,
    FARM64_SYS_IAPSR_G=42,FARM64_SYS_IAPSR_NZCVQG=43,FARM64_SYS_EAPSR_NZCVQ=44,
    FARM64_SYS_EAPSR_G=45,FARM64_SYS_EAPSR_NZCVQG=46,FARM64_SYS_XPSR_NZCVQ=47,
    FARM64_SYS_XPSR_G=48,FARM64_SYS_XPSR_NZCVQG=49,
    FARM64_SYS_FPSCR_NZCVQC=50,FARM64_SYS_FPCXT_S=51,FARM64_SYS_FPCXT_NS=52,
    FARM64_SYS_FPDSCR_NS=53,FARM64_SYS_LO_BRANCH_INFO=54,FARM64_SYS_CCR=55,
    FARM64_SYS_FPCCR=56,FARM64_SYS_FPCCR_NS=57,FARM64_SYS_FPCAR=58,FARM64_SYS_FPCAR_NS=59
};
enum farm64_vector_element {
    FARM64_ELEMENT_NONE=0, FARM64_ELEMENT_I8=1, FARM64_ELEMENT_I16=2,
    FARM64_ELEMENT_I32=3, FARM64_ELEMENT_I64=4, FARM64_ELEMENT_S8=5,
    FARM64_ELEMENT_S16=6, FARM64_ELEMENT_S32=7, FARM64_ELEMENT_S64=8,
    FARM64_ELEMENT_U8=9, FARM64_ELEMENT_U16=10, FARM64_ELEMENT_U32=11,
    FARM64_ELEMENT_U64=12, FARM64_ELEMENT_F16=13, FARM64_ELEMENT_F32=14,
    FARM64_ELEMENT_F64=15, FARM64_ELEMENT_P8=16, FARM64_ELEMENT_P16=17,
    FARM64_ELEMENT_P64=18, FARM64_ELEMENT_BF16=19
};
enum farm64_access { FARM64_ACCESS_NONE=0, FARM64_ACCESS_READ=1, FARM64_ACCESS_WRITE=2,
    FARM64_ACCESS_READ_WRITE=3, FARM64_ACCESS_CONDITIONAL_READ=4, FARM64_ACCESS_CONDITIONAL_WRITE=5 };
enum farm64_feature {
    FARM64_FEATURE_THUMB=0, FARM64_FEATURE_THUMB2=1, FARM64_FEATURE_DSP=2,
    FARM64_FEATURE_DIVIDE=3, FARM64_FEATURE_VFP=4, FARM64_FEATURE_NEON=5,
    FARM64_FEATURE_FP16=6, FARM64_FEATURE_BF16=7, FARM64_FEATURE_FHM=8,
    FARM64_FEATURE_FCMA=9, FARM64_FEATURE_DOTPROD=10, FARM64_FEATURE_I8MM=11,
    FARM64_FEATURE_JSCVT=12, FARM64_FEATURE_AES=13, FARM64_FEATURE_SHA1=14,
    FARM64_FEATURE_SHA256=15, FARM64_FEATURE_CRC32=16, FARM64_FEATURE_ACQUIRE_RELEASE=17,
    FARM64_FEATURE_VIRTUALIZATION=18, FARM64_FEATURE_SECURITY=19,
    FARM64_FEATURE_JAZELLE=20, FARM64_FEATURE_PAN=21, FARM64_FEATURE_TRF=22,
    FARM64_FEATURE_CLRBHB=23, FARM64_FEATURE_SB=24, FARM64_FEATURE_RAS=25,
    FARM64_FEATURE_RDM=26, FARM64_FEATURE_HALF_CONVERT=27,FARM64_FEATURE_MVE=28,
    FARM64_FEATURE_MVE_FLOAT=29,FARM64_FEATURE_LOW_OVERHEAD_BRANCH=30,
    FARM64_FEATURE_M_MAIN=31,FARM64_FEATURE_PAC_BTI=32,FARM64_FEATURE_CDE=33,
    FARM64_FEATURE_FP_DOUBLE=34,FARM64_FEATURE_FP_D32=35,FARM64_FEATURE_THUMB_EE=36
};
#define FARM64_FEATURE_BIT(feature) (UINT64_C(1) << (feature))
#define FARM64_FEATURES_ALL ((UINT64_C(1) << 37) - 1)
enum farm64_immediate_carry { FARM64_CARRY_UNSPECIFIED=0,FARM64_CARRY_PRESERVE=1,
    FARM64_CARRY_CLEAR=2,FARM64_CARRY_SET=3 };

typedef struct Farm64OperandV2 {
    Farm64Operand common;
    uint32_t struct_size, version;
    uint32_t register_id, register_class, register_bits, index_id, index_class;
    uint32_t shift_register_id, shift_register_class, system_register_id;
    uint32_t field_mask, element_type, element_bits, lanes, count, stride, alignment, memory_mode;
} Farm64OperandV2;
typedef struct Farm64MetadataV2 {
    Farm64Metadata common;
    uint32_t struct_size, version, profile, flags, immediate_carry, mnemonic_id, it_mask;
    uint8_t mnemonic[32], vector_suffix[16];
    uint64_t required_features;
} Farm64MetadataV2;
enum farm64_vector_predicate {FARM64_PREDICATE_NONE=0,FARM64_PREDICATE_THEN=1,FARM64_PREDICATE_ELSE=2};
typedef struct Farm64Predication {
    uint32_t struct_size,version,last_in_it,vector_predicate,vpt_mask;
} Farm64Predication;
FARM64_API int32_t farm64_instruction_predication(const Farm64Instruction *instruction,Farm64Predication *out);
FARM64_API int32_t farm64_instruction_set_predication(Farm64Instruction *instruction,const Farm64Predication *value);
typedef struct Farm64Analysis {
    uint32_t struct_size, version, register_count, system_register_count;
    uint32_t memory_count, operand_count, flags_read, flags_written, flow_control;
    uint32_t operand_access[8];
} Farm64Analysis;
typedef struct Farm64RegisterUse {
    uint32_t id, class_, bits, access;
    uint8_t name[16];
} Farm64RegisterUse;
typedef struct Farm64MemoryUse {
    /* For a banked address, address.system_register_id identifies the actual
     * base bank and address.common.register_name is its architectural name. */
    Farm64OperandV2 address;
    uint32_t size_bytes, access;
} Farm64MemoryUse;

/* Handles are owned, must be freed once, and cannot be used after free.
 * Instructions remain valid after their decoder is freed.
 * Shared reads are allowed; mutations require exclusive access.
 * Null handles are rejected (free(NULL) is allowed). Other invalid pointers,
 * overlapping output ranges, and concurrent mutations violate the contract.
 * The decoder copies the input; NULL data is accepted only with length zero.
 * A32/Thumb addresses must fit uint32_t. BE8 code uses LITTLE_ENDIAN.
 * Modes are explicit; interworking branches do not switch decoder mode.
 * condition uses the architectural 4-bit field, 14=AL.
 * word stores Thumb-2 first halfword in its upper 16 bits.
 */
FARM64_API uint32_t farm64_abi_version(void);
FARM64_API uint32_t farm64_api_version(void);
FARM64_API int32_t farm64_decoder_create(const uint8_t *data, size_t length,
    uint64_t ip, uint32_t mode, uint32_t byte_order, Farm64Decoder **out);
FARM64_API void farm64_decoder_free(Farm64Decoder *decoder);
/* UNMATCHED still returns an owned invalid instruction; END returns NULL. */
FARM64_API int32_t farm64_decoder_next(Farm64Decoder *decoder, Farm64Instruction **out);
FARM64_API void farm64_instruction_free(Farm64Instruction *instruction);
FARM64_API int32_t farm64_instruction_metadata(const Farm64Instruction *instruction,
    Farm64Metadata *out);
/* Inspect common typed operands. Names are NUL-terminated UTF-8; empty means
 * absent. lane=UINT32_MAX means absent; predicate: 0=none, 1=zeroing, 2=merging.
 * SIGNED value is a two's-complement int64_t; FLOAT value holds f32 bits.
 * Register-list masks use AArch32 register numbers as bit indices.
 * Advanced A64 operands outside this projection return kind=OTHER.
 * Out-of-range indices return BAD_OPERAND and leave output unchanged. */
FARM64_API int32_t farm64_instruction_operand(const Farm64Instruction *instruction,
    size_t index, Farm64Operand *out);
/* required includes NUL. buffer=NULL/capacity=0 queries the size, returning
 * BUFFER_TOO_SMALL. An undersized nonempty buffer is cleared to "". */
FARM64_API int32_t farm64_instruction_format(const Farm64Instruction *instruction,
    uint8_t *buffer, size_t capacity, size_t *required);
/* Encoding and existing GP/immediate edits support A64, A32 and Thumb.
 * Outputs of encode/metadata are unchanged on error.
 * An edit changes semantics; metadata.word retains the original decoded word.
 * A32 GP edits require bits=32, number<=15,use_sp=0 (SP has number13). */
FARM64_API int32_t farm64_instruction_encode(const Farm64Instruction *instruction, uint32_t *word);
FARM64_API int32_t farm64_instruction_set_gp_register(Farm64Instruction *instruction,
    size_t operand, uint32_t number, uint32_t bits, uint32_t use_sp);
FARM64_API int32_t farm64_instruction_set_immediate(Farm64Instruction *instruction,
    size_t operand, uint64_t value);

/* v2 outputs set struct_size and version=2. memory_mode:0=offset,1=pre,2=post.
 * Scalar memory subtract flag preserves the encoded sign even for zero offset.
 * Vector lists project first register, count, stride, lanes, lane/all-lanes.
 * Status field_mask: c=1,x=2,s=4,f=8; mask0 is the unqualified read form.
 * Barrier value16 denotes TSB csync. Metadata flags:1=in IT block,2=modified.
 * A64 retains the v1 operand projection; advanced A64 operands remain OTHER. */
FARM64_API int32_t farm64_instruction_operand_v2(const Farm64Instruction *instruction,
    size_t index, Farm64OperandV2 *out);
FARM64_API int32_t farm64_instruction_metadata_v2(const Farm64Instruction *instruction,
    Farm64MetadataV2 *out);
/* AArch32-only replacement; use a v2 accessor result as the edit's starting
 * point. Syntactic fields are checked; encode checks architectural legality. */
FARM64_API int32_t farm64_instruction_set_operand_v2(Farm64Instruction *instruction,
    size_t index, const Farm64OperandV2 *operand);
/* Existing creator selects Application profile with every extension enabled.
 * v2 enables explicit admission. Unknown AArch32 feature bits are rejected.
 * A64 requires Application profile and ignores the AArch32 feature mask. */
FARM64_API int32_t farm64_decoder_create_v2(const uint8_t *data, size_t length,
    uint64_t ip, uint32_t mode, uint32_t byte_order, uint32_t profile,
    uint64_t features, Farm64Decoder **out);
/* Canonical encode word has Thumb-2 first halfword high. Use encode_bytes for
 * executable byte order. required is the exact 2/4-byte length, without NUL;
 * buffer=NULL/capacity=0 queries it. Buffer is unchanged if too small.
 * A64 accepts LITTLE_ENDIAN. Outputs stay unchanged on encoding errors. */
FARM64_API int32_t farm64_instruction_encode_bytes(const Farm64Instruction *instruction,
    uint32_t byte_order, uint8_t *buffer, size_t capacity, size_t *required);
FARM64_API int32_t farm64_instruction_set_register(Farm64Instruction *instruction,
    size_t operand, uint32_t register_id);
FARM64_API int32_t farm64_instruction_set_branch_target(Farm64Instruction *instruction,
    uint64_t target);
FARM64_API int32_t farm64_instruction_set_condition(Farm64Instruction *instruction,
    uint32_t condition);
FARM64_API int32_t farm64_instruction_set_memory_displacement(Farm64Instruction *instruction,
    int64_t displacement);
/* Stable register-ID memory edits are AArch32-only. GP and MVE vector IDs
 * are accepted; encoding checks architectural address constraints. */
FARM64_API int32_t farm64_instruction_set_memory_base(Farm64Instruction *instruction,
    uint32_t register_id);
FARM64_API int32_t farm64_instruction_set_memory_index(Farm64Instruction *instruction,
    uint32_t register_id);
FARM64_API int32_t farm64_instruction_set_ip(Farm64Instruction *instruction,
    uint64_t ip, uint32_t relocate);
FARM64_API int32_t farm64_instruction_set_immediate_carry(Farm64Instruction *instruction,
    uint32_t carry);
/* AArch32-only S-bit, width and vector-suffix edits; encoding validates the
 * resulting combination. Suffix bytes include the leading dot, need no NUL. */
FARM64_API int32_t farm64_instruction_set_flags(Farm64Instruction *instruction,
    uint32_t sets_flags);
FARM64_API int32_t farm64_instruction_set_length(Farm64Instruction *instruction,
    uint32_t length);
FARM64_API int32_t farm64_instruction_set_vector_suffix(Farm64Instruction *instruction,
    const uint8_t *suffix, size_t length);
/* Fresh AArch32 construction starts with zero operands and length4. Obtain
 * mnemonic tokens by lookup or metadata; tokens are local to the library build,
 * rather than permanently numbered ISA constants. Set count before operands.
 * These construction/semantic metadata setters return UNSUPPORTED for A64. */
FARM64_API int32_t farm64_a32_mnemonic_id(const uint8_t *name, size_t length,
    uint32_t *out);
FARM64_API int32_t farm64_instruction_create(uint32_t mode, uint32_t mnemonic_id,
    uint64_t ip, Farm64Instruction **out);
FARM64_API int32_t farm64_instruction_set_mnemonic(Farm64Instruction *instruction,
    uint32_t mnemonic_id);
FARM64_API int32_t farm64_instruction_set_operand_count(Farm64Instruction *instruction,
    size_t count);
FARM64_API int32_t farm64_instruction_set_profile(Farm64Instruction *instruction,
    uint32_t profile);
FARM64_API int32_t farm64_instruction_set_it_state(Farm64Instruction *instruction,
    uint32_t in_it_block, uint32_t it_mask);
/* AArch32 analysis is allocation-free. Index accessors use the counts returned
 * by analyze; out-of-range indices leave output unchanged. A64 returns UNSUPPORTED. */
FARM64_API int32_t farm64_instruction_analyze(const Farm64Instruction *instruction,
    Farm64Analysis *out);
FARM64_API int32_t farm64_instruction_used_register(const Farm64Instruction *instruction,
    size_t index, Farm64RegisterUse *out);
FARM64_API int32_t farm64_instruction_used_system_register(const Farm64Instruction *instruction,
    size_t index, Farm64RegisterUse *out);
FARM64_API int32_t farm64_instruction_used_memory(const Farm64Instruction *instruction,
    size_t index, Farm64MemoryUse *out);

#ifdef __cplusplus
}
#endif
#endif
