#ifndef FARM64_HPP
#define FARM64_HPP
#include "farm64.h"
#include <memory>
#include <array>
#include <stdexcept>
#include <string>

namespace farm64 {
struct decoder_deleter { void operator()(Farm64Decoder *p) const noexcept { farm64_decoder_free(p); } };
struct instruction_deleter { void operator()(Farm64Instruction *p) const noexcept { farm64_instruction_free(p); } };
using decoder = std::unique_ptr<Farm64Decoder, decoder_deleter>;
using instruction = std::unique_ptr<Farm64Instruction, instruction_deleter>;

inline decoder make_decoder(const uint8_t *data, size_t length, uint64_t ip,
                            uint32_t mode, uint32_t byte_order = FARM64_LITTLE_ENDIAN) {
    Farm64Decoder *p = nullptr;
    if (farm64_decoder_create(data, length, ip, mode, byte_order, &p) != FARM64_OK)
        throw std::invalid_argument("invalid farm64 decoder arguments");
    return decoder(p);
}
inline decoder make_decoder(const uint8_t *data, size_t length, uint64_t ip,
                            uint32_t mode, uint32_t byte_order, uint32_t profile,
                            uint64_t features) {
    Farm64Decoder *p = nullptr;
    if (farm64_decoder_create_v2(data, length, ip, mode, byte_order, profile, features, &p) != FARM64_OK)
        throw std::invalid_argument("invalid farm64 decoder options");
    return decoder(p);
}
inline instruction next(Farm64Decoder *d) {
    Farm64Instruction *p = nullptr;
    const auto status = farm64_decoder_next(d, &p);
    if (status != FARM64_OK && status != FARM64_UNMATCHED && status != FARM64_END)
        throw std::invalid_argument("invalid farm64 decoder handle");
    return instruction(p);
}
inline std::string format(const Farm64Instruction *i) {
    size_t required = 0;
    if (farm64_instruction_format(i, nullptr, 0, &required) != FARM64_BUFFER_TOO_SMALL)
        throw std::invalid_argument("invalid farm64 instruction handle");
    std::string result(required, '\0');
    if (farm64_instruction_format(i, reinterpret_cast<uint8_t *>(&result[0]), result.size(), &required) != FARM64_OK)
        throw std::runtime_error("farm64 formatting failed");
    result.resize(required - 1);
    return result;
}
inline void check(int32_t status) {
    if (status != FARM64_OK) throw std::invalid_argument("invalid or unsupported farm64 operation");
}
inline uint32_t mnemonic_id(const std::string &name) {
    uint32_t id = 0;
    check(farm64_a32_mnemonic_id(reinterpret_cast<const uint8_t *>(name.data()), name.size(), &id));
    return id;
}
inline instruction make_instruction(uint32_t mode, const std::string &name, uint64_t ip = 0) {
    Farm64Instruction *p = nullptr;
    check(farm64_instruction_create(mode,mnemonic_id(name),ip,&p));
    return instruction(p);
}
inline Farm64OperandV2 empty_operand(uint32_t kind) {
    Farm64OperandV2 result{};
    result.struct_size = sizeof(result); result.version = 2; result.common.kind = kind;
    result.register_id = result.index_id = result.shift_register_id = result.system_register_id = UINT32_MAX;
    result.common.lane = UINT32_MAX;
    return result;
}
inline Farm64MetadataV2 metadata(const Farm64Instruction *i) {
    Farm64MetadataV2 result{}; check(farm64_instruction_metadata_v2(i, &result)); return result;
}
inline Farm64OperandV2 operand(const Farm64Instruction *i, size_t index) {
    Farm64OperandV2 result{}; check(farm64_instruction_operand_v2(i, index, &result)); return result;
}
inline uint32_t encode(const Farm64Instruction *i) {
    uint32_t result = 0; check(farm64_instruction_encode(i, &result)); return result;
}
struct encoded_instruction { std::array<uint8_t,4> bytes{}; size_t length = 0; };
inline encoded_instruction encode_bytes(const Farm64Instruction *i, uint32_t order = FARM64_LITTLE_ENDIAN) {
    encoded_instruction result;
    check(farm64_instruction_encode_bytes(i, order, result.bytes.data(), result.bytes.size(), &result.length));
    return result;
}
inline void set_register(Farm64Instruction *i, size_t index, uint32_t id) {
    check(farm64_instruction_set_register(i,index,id));
}
inline void set_immediate(Farm64Instruction *i, size_t index, uint64_t value) {
    check(farm64_instruction_set_immediate(i,index,value));
}
inline void set_operand(Farm64Instruction *i, size_t index, const Farm64OperandV2 &value) {
    check(farm64_instruction_set_operand_v2(i,index,&value));
}
inline void set_operand_count(Farm64Instruction *i, size_t count) {
    check(farm64_instruction_set_operand_count(i,count));
}
inline void set_mnemonic(Farm64Instruction *i, const std::string &name) {
    check(farm64_instruction_set_mnemonic(i,mnemonic_id(name)));
}
inline void set_profile(Farm64Instruction *i, uint32_t profile) {
    check(farm64_instruction_set_profile(i,profile));
}
inline void set_it_state(Farm64Instruction *i, bool in_it_block, uint32_t mask = 0) {
    check(farm64_instruction_set_it_state(i,in_it_block ? 1 : 0,mask));
}
inline void set_branch_target(Farm64Instruction *i, uint64_t target) {
    check(farm64_instruction_set_branch_target(i,target));
}
inline void set_condition(Farm64Instruction *i, uint32_t condition) {
    check(farm64_instruction_set_condition(i,condition));
}
inline void set_memory_displacement(Farm64Instruction *i, int64_t displacement) {
    check(farm64_instruction_set_memory_displacement(i,displacement));
}
inline void set_memory_base(Farm64Instruction *i, uint32_t id) {
    check(farm64_instruction_set_memory_base(i,id));
}
inline void set_memory_index(Farm64Instruction *i, uint32_t id) {
    check(farm64_instruction_set_memory_index(i,id));
}
inline void set_ip(Farm64Instruction *i, uint64_t ip, bool relocate = false) {
    check(farm64_instruction_set_ip(i,ip,relocate ? 1 : 0));
}
inline void set_immediate_carry(Farm64Instruction *i, uint32_t carry) {
    check(farm64_instruction_set_immediate_carry(i,carry));
}
inline void set_flags(Farm64Instruction *i, bool sets_flags) {
    check(farm64_instruction_set_flags(i, sets_flags ? 1 : 0));
}
inline void set_length(Farm64Instruction *i, uint32_t length) {
    check(farm64_instruction_set_length(i, length));
}
inline void set_vector_suffix(Farm64Instruction *i, const std::string &suffix) {
    check(farm64_instruction_set_vector_suffix(i, reinterpret_cast<const uint8_t *>(suffix.data()), suffix.size()));
}
inline Farm64Analysis analyze(const Farm64Instruction *i) {
    Farm64Analysis result{}; check(farm64_instruction_analyze(i,&result)); return result;
}
inline Farm64Predication predication(const Farm64Instruction *i) {
    Farm64Predication result{};check(farm64_instruction_predication(i,&result));return result;
}
inline void set_predication(Farm64Instruction *i,const Farm64Predication &value) {
    check(farm64_instruction_set_predication(i,&value));
}
inline Farm64RegisterUse used_register(const Farm64Instruction *i, size_t index) {
    Farm64RegisterUse result{}; check(farm64_instruction_used_register(i,index,&result)); return result;
}
inline Farm64RegisterUse used_system_register(const Farm64Instruction *i, size_t index) {
    Farm64RegisterUse result{}; check(farm64_instruction_used_system_register(i,index,&result)); return result;
}
inline Farm64MemoryUse used_memory(const Farm64Instruction *i, size_t index) {
    Farm64MemoryUse result{}; check(farm64_instruction_used_memory(i,index,&result)); return result;
}
} // namespace farm64
#endif
