import contextlib
import io
import sys
import unittest
from unittest.mock import Mock

from retry_known_web_stream_flakes import (
    KNOWN_STREAM_FAILURES,
    is_known_stream_failure,
    main,
    run_attempt,
    run_with_retry,
)


def failure_output(*names: str) -> str:
    lines = [f"00:56 +3147 ~54 -1: {name} [E]" for name in names]
    return "\n".join([*lines, "Some tests failed.", "sendResult result=false"])


class KnownWebStreamRetryTest(unittest.TestCase):
    def test_each_observed_failure_is_recognized(self):
        for name in KNOWN_STREAM_FAILURES:
            with self.subTest(name=name):
                self.assertTrue(is_known_stream_failure(failure_output(name)))

    def test_ansi_and_duplicate_puppeteer_logs_are_recognized(self):
        output = failure_output("mirror_array_enum_stream_twin_normal")
        output = output.replace("[E]", "\x1b[1m\x1b[31m[E]\x1b[0m")
        output += "\n[puppeteer console] [log] " + output
        self.assertTrue(is_known_stream_failure(output))

    def test_multiple_known_failures_are_recognized(self):
        self.assertTrue(is_known_stream_failure(failure_output(*KNOWN_STREAM_FAILURES)))

    def test_any_unrelated_failure_disables_retry(self):
        output = failure_output("mirror_array_enum_stream_twin_normal", "unrelated regression")
        self.assertFalse(is_known_stream_failure(output))

    def test_colon_prefix_does_not_turn_an_unrelated_failure_into_a_known_one(self):
        output = failure_output("unrelated regression: mirror_array_enum_stream_twin_normal")
        self.assertFalse(is_known_stream_failure(output))
        execute = Mock(return_value=(7, output))
        self.assertEqual(run_with_retry(["command"], execute), 7)
        execute.assert_called_once_with(["command"])

    def test_timestamped_ci_reporter_lines_are_recognized(self):
        output = failure_output("mirror_array_enum_stream_twin_normal")
        output = "\n".join("2027-01-01T06:24:06.1869452Z " + line for line in output.splitlines())
        self.assertTrue(is_known_stream_failure(output))

    def test_unknown_variants_do_not_expand_the_allowlist(self):
        self.assertFalse(is_known_stream_failure(failure_output("mirror_array_enum_stream_twin_sync")))

    def test_incomplete_test_run_is_not_retried(self):
        output = failure_output("mirror_array_enum_stream_twin_normal")
        self.assertFalse(is_known_stream_failure(output.replace("sendResult result=false", "")))
        self.assertFalse(is_known_stream_failure(output.replace("Some tests failed.", "")))

    def test_build_and_browser_startup_errors_are_not_retried(self):
        for output in ["error: could not compile", "Exception: Websocket url not found.", "Some tests failed."]:
            with self.subTest(output=output):
                self.assertFalse(is_known_stream_failure(output))

    def test_unrecognized_error_line_disables_retry(self):
        output = failure_output("mirror_array_enum_stream_twin_normal") + "\nunknown error [E]"
        self.assertFalse(is_known_stream_failure(output))

    def test_success_runs_once(self):
        execute = Mock(return_value=(0, "All tests passed!"))
        self.assertEqual(run_with_retry(["command"], execute), 0)
        execute.assert_called_once_with(["command"])

    def test_unrelated_failure_is_preserved_without_retry(self):
        execute = Mock(return_value=(7, failure_output("unrelated regression")))
        self.assertEqual(run_with_retry(["command"], execute), 7)
        execute.assert_called_once_with(["command"])

    def test_known_flake_retries_the_exact_complete_command(self):
        command = ["./frb_internal", "test-dart-web", "--package", "frb_example/pure_dart", "--wasm"]
        execute = Mock(side_effect=[(255, failure_output("mirror_array_enum_stream_twin_normal")), (0, "All tests passed!")])
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(run_with_retry(command, execute), 0)
        self.assertEqual(execute.call_count, 2)
        self.assertTrue(all(call.args == (command,) for call in execute.call_args_list))

    def test_persistent_flake_still_fails_after_exactly_two_attempts(self):
        execute = Mock(return_value=(255, failure_output("mirror_array_enum_stream_twin_normal")))
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(run_with_retry(["command"], execute), 255)
        self.assertEqual(execute.call_count, 2)

    def test_unrelated_error_on_retry_is_preserved(self):
        execute = Mock(side_effect=[(1, failure_output("mirror_array_enum_stream_twin_normal")), (17, "compile failed")])
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(run_with_retry(["command"], execute), 17)
        self.assertEqual(execute.call_count, 2)

    def test_child_output_and_exit_code_are_preserved(self):
        with contextlib.redirect_stdout(io.StringIO()) as output:
            exit_code, transcript = run_attempt([sys.executable, "-c", "import sys; print('child output'); sys.exit(7)"])
        self.assertEqual(exit_code, 7)
        self.assertEqual(transcript, "child output\n")
        self.assertEqual(output.getvalue(), transcript)

    def test_missing_command_fails(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(main([]), 2)


if __name__ == "__main__":
    unittest.main()
