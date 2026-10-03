#include "farm64.hpp"
#include <cassert>
#include <utility>

int main() {
    const uint8_t code[] = {0x01, 0x20, 0x70, 0x47};
    auto d = farm64::make_decoder(code, sizeof(code), 0, FARM64_THUMB);
    auto first = farm64::next(d.get());
    assert(farm64::format(first.get()) == "movs r0, #0x1");
    auto moved = std::move(first);
    assert(!first && moved);
    assert(farm64::encode(moved.get()) == 0x2001);
    farm64::set_register(moved.get(),0,FARM64_R(3));
    farm64::set_immediate(moved.get(),1,17);
    assert(farm64::encode(moved.get()) == 0x2311);
    const auto encoded = farm64::encode_bytes(moved.get(),FARM64_BIG_ENDIAN);
    assert(encoded.length == 2 && encoded.bytes[0] == 0x23 && encoded.bytes[1] == 0x11);
    const auto meta = farm64::metadata(moved.get());
    assert(meta.common.length == 2 && meta.immediate_carry == FARM64_CARRY_PRESERVE);
    const auto use = farm64::analyze(moved.get());
    assert(use.flags_written != 0 && use.operand_access[0] == FARM64_ACCESS_WRITE);
    auto second = farm64::next(d.get());
    assert(farm64::format(second.get()) == "bx lr");
    assert(!farm64::next(d.get()));
    d.reset();
    assert(farm64::format(second.get()) == "bx lr");
    bool caught = false;
    try { (void)farm64::make_decoder(nullptr, 1, 0, FARM64_A64); }
    catch (const std::invalid_argument &) { caught = true; }
    assert(caught);
    const uint8_t vector_code[] = {0x42,0x08,0x00,0xf2};
    auto vector_decoder = farm64::make_decoder(vector_code,sizeof(vector_code),0,FARM64_A32,
        FARM64_LITTLE_ENDIAN,FARM64_REALTIME,FARM64_FEATURES_ALL);
    auto vector = farm64::next(vector_decoder.get());
    auto op = farm64::operand(vector.get(),0);
    assert(op.register_id == FARM64_Q(0) && op.element_type == FARM64_ELEMENT_I8);
    op.register_id = FARM64_Q(4);
    farm64::set_operand(vector.get(),0,op);
    assert(farm64::encode(vector.get()) == 0xf2008842);
    farm64::set_vector_suffix(vector.get(),".i16");
    assert(farm64::metadata(vector.get()).vector_suffix[2] == '1');
    caught = false;
    try { farm64::set_register(vector.get(),0,FARM64_S(0)); }
    catch (const std::invalid_argument &) { caught = true; }
    assert(caught);
    auto fresh = farm64::make_instruction(FARM64_THUMB,"mov");
    farm64::set_length(fresh.get(),2);
    farm64::set_flags(fresh.get(),true);
    farm64::set_operand_count(fresh.get(),2);
    auto reg = farm64::empty_operand(FARM64_OP_REGISTER);reg.register_id = FARM64_R(2);
    farm64::set_operand(fresh.get(),0,reg);
    auto imm = farm64::empty_operand(FARM64_OP_UNSIGNED);imm.common.value = 7;
    farm64::set_operand(fresh.get(),1,imm);
    assert(farm64::encode(fresh.get()) == 0x2207);
    auto pred = farm64::predication(fresh.get());
    pred.vector_predicate=FARM64_PREDICATE_ELSE;pred.vpt_mask=4;
    farm64::set_predication(fresh.get(),pred);
    assert(farm64::predication(fresh.get()).vector_predicate == FARM64_PREDICATE_ELSE);
    const uint8_t vpt_code[] = {0x71,0xfe,0x4d,0x8f,0x22,0xef,0x44,0x08,0x28,0xef,0x4a,0x68};
    auto m_decoder = farm64::make_decoder(vpt_code,sizeof(vpt_code),0,FARM64_THUMB,
        FARM64_LITTLE_ENDIAN,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL);
    auto vpst = farm64::next(m_decoder.get());
    auto then_op = farm64::next(m_decoder.get());
    auto else_op = farm64::next(m_decoder.get());
    assert(farm64::predication(then_op.get()).vector_predicate == FARM64_PREDICATE_THEN);
    assert(farm64::predication(else_op.get()).vector_predicate == FARM64_PREDICATE_ELSE);
    assert(farm64::encode(then_op.get()) == 0xef220844 && farm64::encode(else_op.get()) == 0xef28684a);
    assert(!farm64::next(m_decoder.get()));
    const uint8_t m_memory[] = {0x92,0xfc,0x47,0x2f};
    auto mem_decoder = farm64::make_decoder(m_memory,sizeof(m_memory),0,FARM64_THUMB,
        FARM64_LITTLE_ENDIAN,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL);
    auto gather = farm64::next(mem_decoder.get());
    auto address = farm64::operand(gather.get(),1);
    assert(address.common.kind == FARM64_OP_MVE_MEMORY && address.index_id == FARM64_Q(3));
    address.index_id = FARM64_Q(4);
    farm64::set_operand(gather.get(),1,address);
    assert(farm64::encode(gather.get()) == 0xfc922f49);
    const uint8_t select_code[] = {0x5f,0xea,0x02,0x80};
    auto sel_decoder = farm64::make_decoder(select_code,sizeof(select_code),0,FARM64_THUMB,
        FARM64_LITTLE_ENDIAN,FARM64_MICROCONTROLLER,FARM64_FEATURES_ALL);
    auto sel = farm64::next(sel_decoder.get());
    auto zero = farm64::operand(sel.get(),1);
    assert(zero.register_id == FARM64_ZR && zero.register_class == FARM64_REGISTER_ZERO);
    zero.register_id = FARM64_R(1);
    farm64::set_operand(sel.get(),1,zero);
    assert(farm64::encode(sel.get()) == 0xea518002);
    auto wide = farm64::make_instruction(FARM64_THUMB,"addw");
    farm64::set_operand_count(wide.get(),3);
    auto wide_reg = farm64::empty_operand(FARM64_OP_REGISTER);wide_reg.register_id=FARM64_R(1);
    farm64::set_operand(wide.get(),0,wide_reg);
    farm64::set_operand(wide.get(),1,wide_reg);
    auto wide_imm = farm64::empty_operand(FARM64_OP_UNSIGNED);wide_imm.common.value=3;
    farm64::set_operand(wide.get(),2,wide_imm);
    assert(farm64::encode(wide.get()) == 0xf2010103);
    farm64::set_mnemonic(wide.get(),"subw");
    farm64::set_immediate(wide.get(),2,5);
    assert(farm64::encode(wide.get()) == 0xf2a10105);
    wide_reg.register_id=FARM64_R(2);farm64::set_operand(wide.get(),0,wide_reg);
    wide_reg.register_id=FARM64_R(15);farm64::set_operand(wide.get(),1,wide_reg);
    wide_imm.common.value=0;farm64::set_operand(wide.get(),2,wide_imm);
    assert(farm64::metadata(wide.get()).common.word == 0);
    assert(farm64::encode(wide.get()) == 0xf2af0200);
    assert(farm64::format(wide.get()) == "subw r2, pc, #0x0");
    return 0;
}
