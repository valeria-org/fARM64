#include "farm64.h"
#include <assert.h>
#include <stddef.h>
#include <string.h>

_Static_assert(sizeof(Farm64Metadata) == 64, "metadata ABI size");
_Static_assert(offsetof(Farm64Metadata, word) == 24, "metadata ABI offset");
_Static_assert(sizeof(Farm64Operand) == 112, "operand ABI size");
_Static_assert(sizeof(Farm64OperandV2) == 184, "v2 operand ABI size");
_Static_assert(sizeof(Farm64MetadataV2) == 152, "v2 metadata ABI size");
_Static_assert(sizeof(Farm64Analysis) == 68, "analysis ABI size");
_Static_assert(sizeof(Farm64RegisterUse) == 32, "register effect ABI size");
_Static_assert(sizeof(Farm64Predication) == 20, "predication ABI size");

int main(void) {
    const uint8_t a64[] = {0x20, 0x04, 0x00, 0x91}; /* add x0, x1, #1 */
    Farm64Decoder *d = NULL;
    Farm64Instruction *i = NULL;
    Farm64Metadata m;
    Farm64Operand op;
    Farm64OperandV2 op2;
    Farm64MetadataV2 m2;
    Farm64Analysis info;
    Farm64RegisterUse reg_use;
    Farm64MemoryUse mem_use;
    uint8_t text[128];
    size_t required = 0;
    uint32_t word = 0;
    assert(farm64_abi_version() == 1);
    assert(farm64_api_version() == 2);
    assert(farm64_decoder_create(a64, sizeof(a64), 0x1000, FARM64_A64, 0, &d) == FARM64_OK);
    assert(farm64_decoder_next(d, &i) == FARM64_OK);
    farm64_decoder_free(d);
    assert(farm64_instruction_metadata(i, &m) == FARM64_OK);
    assert(m.ip == 0x1000 && m.next_ip == 0x1004 && m.length == 4 && m.operand_count == 3);
    assert(farm64_instruction_operand(i, 0, &op) == FARM64_OK && op.kind == FARM64_OP_REGISTER);
    assert(strcmp((const char *)op.register_name, "x0") == 0 && op.lane == UINT32_MAX);
    assert(farm64_instruction_operand(i, 2, &op) == FARM64_OK && op.kind == FARM64_OP_UNSIGNED && op.value == 1);
    assert(farm64_instruction_operand(i, SIZE_MAX, &op) == FARM64_BAD_OPERAND);
    assert(farm64_instruction_format(i, NULL, 0, &required) == FARM64_BUFFER_TOO_SMALL);
    assert(required > 1 && required < sizeof(text));
    text[0] = 99;
    assert(farm64_instruction_format(i, text, 1, &required) == FARM64_BUFFER_TOO_SMALL && text[0] == 0);
    assert(farm64_instruction_format(i, text, sizeof(text), &required) == FARM64_OK);
    assert(strstr((const char *)text, "x0, x1, #0x1") != NULL);
    assert(farm64_instruction_set_gp_register(i, 0, 5, 64, 0) == FARM64_OK);
    assert(farm64_instruction_set_immediate(i, 2, 7) == FARM64_OK);
    assert(farm64_instruction_encode(i, &word) == FARM64_OK && word == 0x91001c25);
    assert(farm64_instruction_set_gp_register(i, 0, 32, 64, 0) == FARM64_BAD_ARGUMENT);
    farm64_instruction_free(i);

    const uint8_t arm[] = {0x01, 0x00, 0x81, 0xe2};
    assert(farm64_decoder_create(arm, sizeof(arm), 0, FARM64_A32, 0, &d) == FARM64_OK);
    assert(farm64_decoder_next(d, &i) == FARM64_OK);
    assert(farm64_instruction_format(i, text, sizeof(text), &required) == FARM64_OK);
    assert(strcmp((const char *)text, "add r0, r1, #0x1") == 0);
    assert(farm64_instruction_operand(i, 1, &op) == FARM64_OK && strcmp((const char *)op.register_name, "r1") == 0);
    assert(farm64_instruction_encode(i, &word) == FARM64_OK && word == 0xe2810001);
    assert(farm64_instruction_metadata_v2(i, &m2) == FARM64_OK && m2.version == 2 && m2.struct_size == sizeof(m2));
    assert(strcmp((const char *)m2.mnemonic,"add") == 0 && m2.profile == FARM64_APPLICATION);
    assert(farm64_instruction_operand_v2(i,0,&op2) == FARM64_OK && op2.register_id == FARM64_R(0));
    assert(op2.register_class == FARM64_REGISTER_GP && op2.register_bits == 32);
    assert(farm64_instruction_analyze(i,&info) == FARM64_OK && info.register_count == 2);
    assert(info.operand_access[0] == FARM64_ACCESS_WRITE && info.operand_access[1] == FARM64_ACCESS_READ);
    assert(farm64_instruction_used_register(i,0,&reg_use) == FARM64_OK && reg_use.id == FARM64_R(0));
    assert(farm64_instruction_used_register(i,SIZE_MAX,&reg_use) == FARM64_BAD_OPERAND);
    assert(farm64_instruction_set_gp_register(i,0,7,32,0) == FARM64_OK);
    assert(farm64_instruction_set_immediate(i,2,9) == FARM64_OK);
    assert(farm64_instruction_set_condition(i,1) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0x12817009);
    assert(farm64_instruction_encode_bytes(i,FARM64_BIG_ENDIAN,text,sizeof(text),&required) == FARM64_OK && required == 4);
    assert(text[0] == 0x12 && text[1] == 0x81 && text[2] == 0x70 && text[3] == 9);
    assert(farm64_instruction_metadata_v2(i,&m2) == FARM64_OK && (m2.flags & 2) && m2.common.word == 0xe2810001);
    assert(farm64_instruction_set_gp_register(i,0,16,32,0) == FARM64_BAD_ARGUMENT);
    assert(farm64_instruction_set_register(i,0,FARM64_S(0)) == FARM64_BAD_OPERAND);
    farm64_instruction_free(i); farm64_decoder_free(d);

    const uint8_t exclusive[] = {0x52,0xe8,0x03,0x1f}; /* ldrex r1,[r2,#12] */
    assert(farm64_decoder_create(exclusive,sizeof(exclusive),0,FARM64_THUMB,0,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_used_memory(i,0,&mem_use) == FARM64_OK && mem_use.size_bytes == 4 && mem_use.access == FARM64_ACCESS_READ);
    assert(mem_use.address.register_id == FARM64_R(2) && mem_use.address.common.displacement == 12);
    assert(farm64_instruction_set_memory_base(i,FARM64_R(4)) == FARM64_OK);
    assert(farm64_instruction_set_memory_displacement(i,20) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xe8541f05);
    text[0] = 99; required = 0;
    assert(farm64_instruction_encode_bytes(i,0,text,1,&required) == FARM64_BUFFER_TOO_SMALL && text[0] == 99 && required == 4);
    assert(farm64_instruction_encode_bytes(i,0,text,sizeof(text),&required) == FARM64_OK);
    assert(text[0] == 0x54 && text[1] == 0xe8 && text[2] == 5 && text[3] == 0x1f);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t mprofile[] = {0xef,0xf3,0x8a,0x80}; /* mrs r0,msplim_ns */
    assert(farm64_decoder_create_v2(mprofile,sizeof(mprofile),0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,1,&op2) == FARM64_OK && op2.system_register_id == FARM64_SYS_MSPLIM_NS);
    Farm64Predication pred;
    assert(farm64_instruction_predication(i,&pred) == FARM64_OK && pred.struct_size == 20 && pred.version == 2);
    pred.vector_predicate = FARM64_PREDICATE_THEN;pred.vpt_mask=8;pred.last_in_it=1;
    assert(farm64_instruction_set_predication(i,&pred) == FARM64_OK);
    assert(farm64_instruction_predication(i,&pred) == FARM64_OK && pred.vector_predicate == FARM64_PREDICATE_THEN && pred.last_in_it == 1);
    pred.vector_predicate=3;
    assert(farm64_instruction_set_predication(i,&pred) == FARM64_BAD_ARGUMENT);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t srs[] = {0x13,0x05,0x6d,0xf9}; /* srsdb sp!,#19 */
    const uint8_t fp_context[] = {0xd3,0xed,0x83,0xef}; /* vldr fpcxts,[r3,#12] */
    assert(farm64_decoder_create_v2(fp_context,sizeof(fp_context),0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,0,&op2) == FARM64_OK && op2.system_register_id == FARM64_SYS_FPCXT_S);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xedd3ef83);
    assert(farm64_instruction_analyze(i,&info) == FARM64_OK && info.system_register_count >= 3);
    assert(farm64_instruction_used_memory(i,0,&mem_use) == FARM64_OK && mem_use.size_bytes == 4);
    farm64_instruction_free(i);farm64_decoder_free(d);

    assert(farm64_decoder_create(srs,sizeof(srs),0,FARM64_A32,0,&d) == FARM64_OK);
    const uint8_t lazy_context[] = {0x33,0xec,0x80,0x0a}; /* vlldm r3,{d0-d31} */
    Farm64Decoder *lazy_decoder=NULL;
    assert(farm64_decoder_create_v2(lazy_context,sizeof(lazy_context),0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL & ~FARM64_FEATURE_BIT(FARM64_FEATURE_FP_D32),&lazy_decoder) == FARM64_OK);
    assert(farm64_decoder_next(lazy_decoder,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,1,&op2) == FARM64_OK && op2.common.kind == FARM64_OP_VECTOR_LIST && op2.count == 32);
    assert(farm64_instruction_analyze(i,&info) == FARM64_OK && info.memory_count == 5);
    assert(farm64_instruction_used_memory(i,4,&mem_use) == FARM64_OK && mem_use.size_bytes == 128 && mem_use.address.common.displacement == 0x88 && mem_use.access == FARM64_ACCESS_CONDITIONAL_READ);
    int found_fpccr=0;
    for (size_t n=0;n<info.system_register_count;n++) {
        assert(farm64_instruction_used_system_register(i,n,&reg_use) == FARM64_OK);
        if(reg_use.id==FARM64_SYS_FPCCR) found_fpccr=1;
    }
    assert(found_fpccr);
    assert(farm64_instruction_set_register(i,0,FARM64_R(4)) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xec340a80);
    farm64_instruction_free(i);farm64_decoder_free(lazy_decoder);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_used_memory(i,0,&mem_use) == FARM64_OK);
    assert(mem_use.size_bytes == 8 && mem_use.access == FARM64_ACCESS_WRITE);
    assert(mem_use.address.system_register_id == FARM64_SYS_BANKED(0,19));
    assert(strcmp((const char *)mem_use.address.common.register_name,"sp_svc") == 0);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t banked[] = {0x00,0x12,0x05,0xe1}; /* mrs r1,sp_usr */
    assert(farm64_decoder_create(banked,sizeof(banked),0,FARM64_A32,0,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,1,&op2) == FARM64_OK && op2.common.kind == FARM64_OP_SYSTEM_REGISTER);
    assert(op2.system_register_id == FARM64_SYS_BANKED(0,5) && strcmp((const char *)op2.common.register_name,"sp_usr") == 0);
    assert(farm64_instruction_used_system_register(i,0,&reg_use) == FARM64_OK && reg_use.id == FARM64_SYS_BANKED(0,5));
    op2.system_register_id = FARM64_SYS_BANKED(0,6);
    assert(farm64_instruction_set_operand_v2(i,1,&op2) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xe1061200);
    op2.version = 0;
    assert(farm64_instruction_set_operand_v2(i,1,&op2) == FARM64_BAD_ARGUMENT);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t neon[] = {0x42,0x08,0x00,0xf2}; /* vadd.i8 q0,q0,q1 */
    assert(farm64_decoder_create_v2(neon,sizeof(neon),0,FARM64_A32,0,FARM64_REALTIME,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_metadata_v2(i,&m2) == FARM64_OK && m2.profile == FARM64_REALTIME);
    assert((m2.required_features & FARM64_FEATURE_BIT(FARM64_FEATURE_NEON)) != 0);
    assert(strcmp((const char *)m2.vector_suffix,".i8") == 0);
    assert(farm64_instruction_operand_v2(i,0,&op2) == FARM64_OK && op2.common.kind == FARM64_OP_VECTOR_REGISTER);
    assert(op2.register_id == FARM64_Q(0) && op2.register_bits == 128 && op2.element_type == FARM64_ELEMENT_I8);
    assert(farm64_instruction_set_register(i,0,FARM64_Q(3)) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xf2006842);
    farm64_instruction_free(i);farm64_decoder_free(d);
    assert(farm64_decoder_create_v2(neon,sizeof(neon),0,FARM64_A32,0,FARM64_APPLICATION,0,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_UNMATCHED);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t vpt_code[] = {0x71,0xfe,0x4d,0x8f,0x22,0xef,0x44,0x08,0x28,0xef,0x4a,0x68,0x22,0xef,0x44,0x08};
    assert(farm64_decoder_create_v2(vpt_code,sizeof(vpt_code),0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    for (uint32_t slot=0;slot<4;slot++) {
        assert(farm64_decoder_next(d,&i) == FARM64_OK);
        assert(farm64_instruction_predication(i,&pred) == FARM64_OK);
        assert(pred.vector_predicate == (slot==1 ? FARM64_PREDICATE_THEN : slot==2 ? FARM64_PREDICATE_ELSE : FARM64_PREDICATE_NONE));
        assert(farm64_instruction_encode(i,&word) == FARM64_OK);
        farm64_instruction_free(i);
    }
    assert(farm64_decoder_next(d,&i) == FARM64_END && i == NULL);
    farm64_decoder_free(d);

    const uint8_t mve_mem[] = {0xb1,0xed,0x04,0x1f,0x92,0xfc,0x47,0x2f};
    assert(farm64_decoder_create_v2(mve_mem,sizeof(mve_mem),0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,1,&op2) == FARM64_OK && op2.common.kind == FARM64_OP_MVE_MEMORY);
    assert(op2.register_id == FARM64_R(1) && op2.common.displacement == 16 && (op2.common.flags & FARM64_OP_WRITEBACK));
    assert(farm64_instruction_set_memory_base(i,FARM64_R(2)) == FARM64_OK);
    assert(farm64_instruction_set_memory_displacement(i,20) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xedb21f05);
    assert(farm64_instruction_used_memory(i,0,&mem_use) == FARM64_OK && mem_use.size_bytes == 16);
    farm64_instruction_free(i);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,1,&op2) == FARM64_OK && op2.index_id == FARM64_Q(3) && op2.index_class == FARM64_REGISTER_VECTOR);
    assert(farm64_instruction_set_memory_index(i,FARM64_Q(4)) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xfc922f49);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t select[] = {0x5f,0xea,0x02,0x80}; /* csel r0,zr,r2,eq */
    assert(farm64_decoder_create_v2(select,sizeof(select),0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,1,&op2) == FARM64_OK && op2.register_id == FARM64_ZR && op2.register_class == FARM64_REGISTER_ZERO);
    assert(farm64_instruction_analyze(i,&info) == FARM64_OK && info.register_count == 3 && info.flags_read != 0 && info.flags_written == 0);
    assert(farm64_instruction_set_register(i,1,FARM64_R(1)) == FARM64_BAD_OPERAND);
    op2.register_id=FARM64_R(1);
    assert(farm64_instruction_set_operand_v2(i,1,&op2) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xea518002);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t cde[] = {0x00,0xee,0x00,0x00,0x3f,0xfe,0xbf,0xf0};
    assert(farm64_decoder_create_v2(cde,sizeof(cde),0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,0,&op2) == FARM64_OK && op2.common.kind == FARM64_OP_COPROCESSOR && op2.common.value == 0);
    assert(farm64_instruction_set_register(i,1,FARM64_R(3)) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xee003000);
    farm64_instruction_free(i);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,1,&op2) == FARM64_OK && op2.system_register_id == FARM64_SYS_APSR_NZCV);
    assert(farm64_instruction_analyze(i,&info) == FARM64_OK && info.flags_read != 0 && info.flags_written != 0);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t future_branch[] = {0x40,0xf2,0x09,0xe0}; /* bf #8,#16 */
    assert(farm64_decoder_create_v2(future_branch,sizeof(future_branch),0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_operand_v2(i,0,&op2) == FARM64_OK);const uint64_t trigger=op2.common.value;
    assert(farm64_instruction_operand_v2(i,1,&op2) == FARM64_OK);
    const uint64_t target=op2.common.value+2;
    assert(farm64_instruction_set_branch_target(i,target) == FARM64_OK);
    assert(farm64_instruction_metadata(i,&m) == FARM64_OK && m.branch_target == target);
    assert(farm64_instruction_operand_v2(i,0,&op2) == FARM64_OK && op2.common.value == trigger);
    assert(farm64_instruction_analyze(i,&info) == FARM64_OK && info.register_count == 0 && info.system_register_count == 2);
    assert(farm64_instruction_used_system_register(i,0,&reg_use) == FARM64_OK && reg_use.id == FARM64_SYS_LO_BRANCH_INFO && reg_use.access == FARM64_ACCESS_READ_WRITE);
    assert(farm64_instruction_used_system_register(i,1,&reg_use) == FARM64_OK && reg_use.id == FARM64_SYS_CCR && reg_use.access == FARM64_ACCESS_READ);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK);
    farm64_instruction_free(i);farm64_decoder_free(d);

    const uint8_t double_fp[] = {0x31,0xee,0x02,0x0b};
    const uint8_t upper_d[] = {0x6f,0xed,0xbf,0xf0}; /* vcx1 p0,d31,#2047 */
    const uint8_t *optional_fp[] = {double_fp,upper_d};
    const uint32_t optional_feature[] = {FARM64_FEATURE_FP_DOUBLE,FARM64_FEATURE_FP_D32};
    for (size_t kind=0;kind<2;kind++) {
        assert(farm64_decoder_create_v2(optional_fp[kind],4,0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL,&d) == FARM64_OK);
        assert(farm64_decoder_next(d,&i) == FARM64_OK);
        assert(farm64_instruction_metadata_v2(i,&m2) == FARM64_OK && (m2.required_features & FARM64_FEATURE_BIT(optional_feature[kind])) != 0);
        farm64_instruction_free(i);farm64_decoder_free(d);
        assert(farm64_decoder_create_v2(optional_fp[kind],4,0,FARM64_THUMB,0,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL & ~FARM64_FEATURE_BIT(optional_feature[kind]),&d) == FARM64_OK);
        assert(farm64_decoder_next(d,&i) == FARM64_UNMATCHED);
        farm64_instruction_free(i);farm64_decoder_free(d);
    }

    const uint8_t thumb[] = {0x0c, 0xbf, 0x01, 0x20, 0x02, 0x21, 0x00, 0xf0, 0x00, 0xf8, 0x00, 0xec, 0x00, 0x00, 0x00};
    const uint8_t enterx[] = {0xbf,0xf3,0x1f,0x8f};
    assert(farm64_decoder_create_v2(enterx,sizeof(enterx),0,FARM64_THUMB,0,FARM64_APPLICATION,FARM64_FEATURES_ALL,&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_OK);
    assert(farm64_instruction_metadata_v2(i,&m2) == FARM64_OK && (m2.required_features & FARM64_FEATURE_BIT(FARM64_FEATURE_THUMB_EE)) != 0);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xf3bf8f1f);
    farm64_instruction_free(i);farm64_decoder_free(d);
    assert(farm64_decoder_create_v2(enterx,sizeof(enterx),0,FARM64_THUMB,0,FARM64_APPLICATION,FARM64_FEATURES_ALL & ~FARM64_FEATURE_BIT(FARM64_FEATURE_THUMB_EE),&d) == FARM64_OK);
    assert(farm64_decoder_next(d,&i) == FARM64_UNMATCHED);
    farm64_instruction_free(i);farm64_decoder_free(d);
    assert(farm64_decoder_create(thumb, sizeof(thumb), 0x1000, FARM64_THUMB, 0, &d) == FARM64_OK);
    assert(farm64_decoder_next(d, &i) == FARM64_OK); farm64_instruction_free(i);
    assert(farm64_decoder_next(d, &i) == FARM64_OK);
    assert(farm64_instruction_metadata(i, &m) == FARM64_OK && m.condition == 0 && m.sets_flags == 0);
    farm64_instruction_free(i);
    assert(farm64_decoder_next(d, &i) == FARM64_OK);
    assert(farm64_instruction_metadata(i, &m) == FARM64_OK && m.condition == 1);
    farm64_instruction_free(i);
    assert(farm64_decoder_next(d, &i) == FARM64_OK);
    assert(farm64_instruction_metadata(i, &m) == FARM64_OK && m.length == 4 && m.branch_target == 0x100a);
    farm64_instruction_free(i);
    assert(farm64_decoder_next(d, &i) == FARM64_UNMATCHED && i != NULL);
    assert(farm64_instruction_metadata(i, &m) == FARM64_OK && m.invalid == 1 && m.length == 4);
    farm64_instruction_free(i);
    assert(farm64_decoder_next(d, &i) == FARM64_END && i == NULL);
    farm64_decoder_free(d);
    uint32_t add_id = 0;
    assert(farm64_a32_mnemonic_id((const uint8_t *)"add",3,&add_id) == FARM64_OK);
    assert(farm64_instruction_create(FARM64_A32,add_id,0x1000,&i) == FARM64_OK);
    assert(farm64_instruction_set_operand_count(i,3) == FARM64_OK);
    memset(&op2,0,sizeof(op2));op2.struct_size = sizeof(op2);op2.version = 2;
    op2.common.kind = FARM64_OP_REGISTER;op2.common.lane = UINT32_MAX;
    op2.register_id = FARM64_R(0);op2.index_id = op2.shift_register_id = op2.system_register_id = UINT32_MAX;
    assert(farm64_instruction_set_operand_v2(i,0,&op2) == FARM64_OK);
    op2.register_id = FARM64_R(1);
    assert(farm64_instruction_set_operand_v2(i,1,&op2) == FARM64_OK);
    op2.common.kind = FARM64_OP_UNSIGNED;op2.common.value = 1;
    assert(farm64_instruction_set_operand_v2(i,2,&op2) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xe2810001);
    assert(farm64_instruction_set_profile(i,FARM64_REALTIME) == FARM64_OK);
    assert(farm64_instruction_set_flags(i,1) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xe2910001);
    assert(farm64_instruction_set_it_state(i,1,0) == FARM64_BAD_ARGUMENT);
    assert(farm64_instruction_set_operand_count(i,9) == FARM64_BAD_ARGUMENT);
    farm64_instruction_free(i);
    assert(farm64_decoder_create(NULL, 1, 0, 0, 0, &d) == FARM64_BAD_ARGUMENT && d == NULL);
    uint32_t addw_id=0,subw_id=0;
    assert(farm64_a32_mnemonic_id((const uint8_t *)"addw",4,&addw_id) == FARM64_OK);
    assert(farm64_a32_mnemonic_id((const uint8_t *)"subw",4,&subw_id) == FARM64_OK);
    assert(farm64_instruction_create(FARM64_THUMB,addw_id,0,&i) == FARM64_OK);
    assert(farm64_instruction_set_operand_count(i,3) == FARM64_OK);
    memset(&op2,0,sizeof(op2));op2.struct_size=sizeof(op2);op2.version=2;op2.common.lane=UINT32_MAX;
    op2.common.kind=FARM64_OP_REGISTER;op2.register_id=FARM64_R(1);
    op2.index_id=op2.shift_register_id=op2.system_register_id=UINT32_MAX;
    assert(farm64_instruction_set_operand_v2(i,0,&op2) == FARM64_OK);
    assert(farm64_instruction_set_operand_v2(i,1,&op2) == FARM64_OK);
    op2.common.kind=FARM64_OP_UNSIGNED;op2.common.value=3;
    assert(farm64_instruction_set_operand_v2(i,2,&op2) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xf2010103);
    assert(farm64_instruction_set_immediate(i,2,5) == FARM64_OK);
    assert(farm64_instruction_set_mnemonic(i,subw_id) == FARM64_OK);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xf2a10105);
    op2.common.kind=FARM64_OP_REGISTER;op2.register_id=FARM64_R(2);
    assert(farm64_instruction_set_operand_v2(i,0,&op2) == FARM64_OK);
    op2.register_id=FARM64_R(15);
    assert(farm64_instruction_set_operand_v2(i,1,&op2) == FARM64_OK);
    op2.common.kind=FARM64_OP_UNSIGNED;op2.common.value=0;
    assert(farm64_instruction_set_operand_v2(i,2,&op2) == FARM64_OK);
    assert(farm64_instruction_metadata_v2(i,&m2) == FARM64_OK && m2.mnemonic_id == subw_id && m2.common.word == 0);
    assert(farm64_instruction_encode(i,&word) == FARM64_OK && word == 0xf2af0200);
    assert(farm64_instruction_format(i,text,sizeof(text),&required) == FARM64_OK && strcmp((const char *)text,"subw r2, pc, #0x0") == 0);
    assert(farm64_instruction_encode_bytes(i,FARM64_LITTLE_ENDIAN,text,sizeof(text),&required) == FARM64_OK && required == 4);
    assert(text[0]==0xaf && text[1]==0xf2 && text[2]==0 && text[3]==2);
    farm64_instruction_free(i);
    assert(farm64_decoder_create(NULL, 0, 0, 3, 0, &d) == FARM64_BAD_ARGUMENT);
    assert(farm64_decoder_create(NULL, 0, 0, 0, 1, &d) == FARM64_BAD_ARGUMENT);
    assert(farm64_decoder_create(NULL, 0, UINT64_MAX, 1, 0, &d) == FARM64_BAD_ARGUMENT);
    assert(farm64_decoder_create(NULL, 0, 0, 0, 0, &d) == FARM64_OK);
    assert(farm64_decoder_next(d, &i) == FARM64_END && i == NULL);
    farm64_decoder_free(d);
    assert(farm64_decoder_next(NULL, &i) == FARM64_BAD_ARGUMENT);
    assert(farm64_instruction_metadata(NULL, &m) == FARM64_BAD_ARGUMENT);
    assert(farm64_instruction_operand_v2(NULL,0,&op2) == FARM64_BAD_ARGUMENT);
    assert(farm64_instruction_metadata_v2(NULL,&m2) == FARM64_BAD_ARGUMENT);
    assert(farm64_instruction_analyze(NULL,&info) == FARM64_BAD_ARGUMENT);
    assert(farm64_instruction_encode_bytes(NULL,0,text,sizeof(text),&required) == FARM64_BAD_ARGUMENT);
    assert(farm64_decoder_create_v2(NULL,0,0,FARM64_A32,0,0,UINT64_MAX,&d) == FARM64_BAD_ARGUMENT && d == NULL);
    farm64_decoder_free(NULL); farm64_instruction_free(NULL);
    return 0;
}
