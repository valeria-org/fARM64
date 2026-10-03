"""Negative controls for the independent Unicorn execution/metadata verifier.

Run from the repository root with:
python -m unittest discover -s tools -p test_verify_unicorn.py
"""
import copy
import subprocess
import unittest
from unittest.mock import patch

import verify_unicorn as verifier


class UnicornVerifierControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Reuse the ordinary release target: no extra target directory or toolchain.
        subprocess.run(
            ['cargo', 'build', '--release', '--example', 'unicorn_aarch32', '--quiet'],
            cwd=verifier.ROOT,
            check=True,
        )
        executable = verifier.ROOT / 'target/release/examples/unicorn_aarch32'
        if executable.with_suffix('.exe').exists():
            executable = executable.with_suffix('.exe')
        cls.add = verifier.Case('arm', verifier.raw(0xe2810001, 'arm'), 'add r0,r1,#1')
        cls.add_eq = verifier.Case('arm', verifier.raw(0x02810001, 'arm'), 'addeq r0,r1,#1')
        cls.store = verifier.Case('arm', verifier.raw(0xe5810004, 'arm'), 'str r0,[r1,#4]')
        cls.branch = verifier.Case('arm', verifier.raw(0xea000000, 'arm'), 'b IP+8')
        records = verifier.export([cls.add, cls.add_eq, cls.store, cls.branch], executable)
        cls.add_record, cls.eq_record, cls.store_record, cls.branch_record = records
        if any('error' in record for record in records):
            raise RuntimeError('Positive-control ADD/STR/B could not be exported')
        # FCMA indexed D-register forms expose a minimized Unicorn overrun;
        # the corresponding Q-register form is an independent positive control.
        fcma_cases = [
            (mode, kind, verifier.Case(mode, verifier.raw(word, mode), f'FCMA {kind}'))
            for mode in ('arm', 'thumb')
            for kind, word in (('d0', 0xfe800800), ('d16', 0xfec00800), ('q0', 0xfe800840))
        ]
        fcma_records = verifier.export([case for _, _, case in fcma_cases], executable)
        if any('error' in record for record in fcma_records):
            raise RuntimeError('FCMA oracle controls could not be exported')
        cls.fcma = [(mode, kind, case, record)
                    for (mode, kind, case), record in zip(fcma_cases, fcma_records)]

    def test_original_valid_add_passes_execution_and_metadata(self):
        for seed in range(3):
            with self.subTest(seed=seed):
                outcome = verifier.check(self.add, copy.deepcopy(self.add_record), seed)
                self.assertEqual(outcome['status'], 'passed', outcome)
                self.assertIsNone(outcome['original_error'])
                self.assertIsNone(outcome['encoded_error'])
                self.assertEqual(outcome['detail'], [])

    def test_tampered_add_immediate_is_execution_mismatch(self):
        record = copy.deepcopy(self.add_record)
        # Keep the real decoder's ADD #1 reference and metadata; execute ADD #2
        # in place of the fresh encoding to prove comparison catches bad bits.
        record['encoded_hex'] = verifier.raw(0xe2810002, 'arm').hex()
        outcome = verifier.check(self.add, record, 0)
        self.assertEqual(outcome['status'], 'execution_mismatch', outcome)
        self.assertNotEqual(outcome['original']['after']['gp'][0],
                            outcome['encoded']['after']['gp'][0])

    def test_erased_destination_write_is_metadata_mismatch(self):
        record = copy.deepcopy(self.add_record)
        record['registers'] = [r for r in record['registers'] if r['id'] != 0]
        outcome = verifier.check(self.add, record, 0)
        self.assertEqual(outcome['status'], 'metadata_mismatch', outcome)
        self.assertIn('undeclared write r0', outcome['detail'])

    def test_erased_store_memory_is_metadata_mismatch(self):
        valid = verifier.check(self.store, copy.deepcopy(self.store_record), 0)
        self.assertEqual(valid['status'], 'passed', valid)
        record = copy.deepcopy(self.store_record)
        self.assertTrue(record['memory'], 'STR must export its write range')
        record['memory'] = []
        outcome = verifier.check(self.store, record, 0)
        self.assertEqual(outcome['status'], 'metadata_mismatch', outcome)
        self.assertTrue(any(detail.startswith('undeclared memory write ')
                            for detail in outcome['detail']), outcome)

    def test_valid_branch_control_transfer_is_declared(self):
        outcome = verifier.check(self.branch, copy.deepcopy(self.branch_record), 0)
        self.assertEqual(outcome['status'], 'passed', outcome)
        self.assertEqual(outcome['detail'], [])

    def test_erased_branch_flow_and_pc_write_are_metadata_mismatch(self):
        record = copy.deepcopy(self.branch_record)
        self.assertNotEqual(record['flow'], 0, 'B must declare control flow')
        record['flow'] = 0
        record['registers'] = [r for r in record['registers']
                               if not (r['id'] == 15 and r['access'] in verifier.WRITE)]
        outcome = verifier.check(self.branch, record, 0)
        self.assertEqual(outcome['status'], 'metadata_mismatch', outcome)
        self.assertIn('undeclared PC transfer', outcome['detail'])

    def test_emulator_rejection_is_not_a_pass(self):
        rejected = {
            'model': 'negative-control',
            'error': verifier.u.UC_ERR_INSN_INVALID,
            'after': {'gp': [0] * 16},
        }
        with patch.object(verifier, 'execute', return_value=rejected) as execute:
            outcome = verifier.check(self.add, copy.deepcopy(self.add_record), 0)
        self.assertEqual(execute.call_count, 2)
        self.assertEqual(outcome['status'], 'oracle_rejected', outcome)
        self.assertFalse(outcome['status'].startswith('passed'))

    def test_different_emulator_rejections_are_execution_mismatch(self):
        rejected = {'model': 'negative-control', 'error': verifier.u.UC_ERR_INSN_INVALID}
        accepted = {'model': 'negative-control', 'error': None}
        with patch.object(verifier, 'execute', side_effect=[rejected, accepted]):
            outcome = verifier.check(self.add, copy.deepcopy(self.add_record), 0)
        self.assertEqual(outcome['status'], 'execution_mismatch', outcome)
        self.assertEqual(outcome['detail'], 'different emulator errors')

    def test_accepted_raw_word_with_missing_mve_is_not_a_pass(self):
        record = copy.deepcopy(self.add_record)
        record['mode'] = 'mthumb'
        record['required_features'] = 1 << 28  # Feature::Mve
        accepted = {'model': 'negative-control-without-mve', 'error': None}
        with patch.object(verifier, 'execute', return_value=accepted):
            outcome = verifier.check(self.add, record, 0)
        self.assertEqual(outcome['status'], 'oracle_feature_gap', outcome)
        self.assertEqual(outcome['raw_execution'], 'executed')
        self.assertFalse(outcome['status'].startswith('passed'))

    def test_condition_skip_is_reported_separately_from_execution(self):
        # Seed zero clears Z; seed one sets it. Both execute the real EQ ADD.
        skipped = verifier.check(self.add_eq, copy.deepcopy(self.eq_record), 0)
        taken = verifier.check(self.add_eq, copy.deepcopy(self.eq_record), 1)
        self.assertEqual(skipped['status'], 'passed_predicate_skip', skipped)
        self.assertEqual(taken['status'], 'passed', taken)
        self.assertEqual(skipped['detail'], [])
        self.assertEqual(taken['detail'], [])

    def test_fcma_d_register_overrun_is_an_explicit_oracle_bug(self):
        for mode, kind, case, original in self.fcma:
            if kind == 'q0':
                continue
            with self.subTest(mode=mode, destination=kind):
                outcome = verifier.check(case, copy.deepcopy(original), 0)
                self.assertEqual(outcome['status'], 'oracle_known_bug', outcome)
                expected = {'undeclared write s2', 'undeclared write s3'} if kind == 'd0' else {'undeclared write d17'}
                self.assertEqual(set(outcome['detail']), expected, outcome)

    def test_fcma_destination_write_omission_is_not_suppressed(self):
        for mode, kind, case, original in self.fcma:
            if kind != 'd0':
                continue
            with self.subTest(mode=mode):
                record = copy.deepcopy(original)
                destination = [r for r in record['registers'] if r['id'] == 48]
                self.assertTrue(destination, 'D0 must be present in FCMA metadata')
                for r in destination:
                    self.assertIn(r['access'], verifier.WRITE)
                    r['access'] = 1  # Preserve read admission, erase only Write.
                outcome = verifier.check(case, record, 0)
                self.assertEqual(outcome['status'], 'metadata_mismatch', outcome)
                self.assertTrue({'undeclared write s0', 'undeclared write s1'} <= set(outcome['detail']), outcome)

    def test_fcma_q_register_form_passes_without_bug_exception(self):
        for mode, kind, case, original in self.fcma:
            if kind != 'q0':
                continue
            with self.subTest(mode=mode):
                outcome = verifier.check(case, copy.deepcopy(original), 0)
                self.assertEqual(outcome['status'], 'passed', outcome)
                self.assertEqual(outcome['detail'], [])


if __name__ == '__main__':
    unittest.main()
