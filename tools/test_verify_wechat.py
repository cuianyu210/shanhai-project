import unittest

if __package__:
    from .verify_wechat import check_touch, export_errors, size_checks
else:
    from verify_wechat import check_touch, export_errors, size_checks


class WechatChecks(unittest.TestCase):
    def test_zero_exit_does_not_hide_missing_extension(self):
        for line in [
            "WARNING: GDExtension: 未找到“wasm32”库",
            "ERROR: invalid resource",
            "SCRIPT ERROR: failed",
        ]:
            self.assertTrue(export_errors(0, line))
        self.assertTrue(export_errors(1, ""))
        self.assertFalse(export_errors(0, "[ DONE ]"))

    def test_touch_result_requires_a_complete_unique_run(self):
        row = 'WX_CASE {"case":"touch","pass":true}\n'
        end = "WX_DONE checks=1 failed=0\n"
        for body in [
            row,
            end,
            row + row + end,
            row + end + "SCRIPT ERROR: bad",
            row.replace("true", "false") + end,
        ]:
            with self.assertRaises(ValueError):
                check_touch(0, body, {"touch"})
        self.assertTrue(check_touch(0, row + end, {"touch"})["touch"]["pass"])
        red = check_touch(
            1,
            row.replace("true", "false") + end.replace("failed=0", "failed=1"),
            {"touch"},
        )
        self.assertFalse(red["touch"]["pass"])

    def test_budget_boundaries_and_missing_measurements(self):
        mib = 1024**2
        self.assertEqual(size_checks(4 * mib, 30 * mib), (True, True))
        self.assertEqual(size_checks(4 * mib + 1, 30 * mib + 1), (False, False))
        self.assertEqual(size_checks(None, None), (None, None))
        with self.assertRaises(ValueError):
            size_checks(4096, 1)


if __name__ == "__main__":
    unittest.main()
