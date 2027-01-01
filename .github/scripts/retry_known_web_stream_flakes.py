#!/usr/bin/env python3
"""Retry a complete Web test run once, only for observed stream flakes."""

import re
import subprocess
import sys
from collections.abc import Callable, Sequence


# Existing intermittent Web stream failures are tracked in FRB PR #3458.
# Keep this an exact allowlist, not a blanket retry of test/build failures.
KNOWN_STREAM_FAILURES = frozenset({
    "ConcatenateWith static stream sink test",
    "ConcatenateWith static stream sink at 1 test",
    "mirror_array_enum_stream_twin_normal",
})
ANSI_ESCAPE = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
FAILED_TEST = re.compile(
    r"^(?:\d{4}-\d{2}-\d{2}T\S+\s+)?"
    r"(?:\[puppeteer console\] \[log\] )?"
    r"\d{2,}:\d{2}(?::\d{2})? \+\d+(?: ~\d+)?(?: -\d+)?"
    r": (?P<name>.+) \[E\]\s*$"
)


def is_known_stream_failure(output: str) -> bool:
    output = ANSI_ESCAPE.sub("", output)
    if "Some tests failed." not in output or "sendResult result=false" not in output:
        return False
    failed_lines = [line for line in output.splitlines() if "[E]" in line]
    if not failed_lines:
        return False
    for line in failed_lines:
        match = FAILED_TEST.search(line)
        if match is None or match.group("name") not in KNOWN_STREAM_FAILURES:
            return False
    return True


def run_attempt(command: Sequence[str]) -> tuple[int, str]:
    with subprocess.Popen(
        command,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        bufsize=1,
    ) as process:
        assert process.stdout is not None
        lines = []
        for line in process.stdout:
            print(line, end="", flush=True)
            lines.append(line)
        return process.wait(), "".join(lines)


def run_with_retry(
    command: Sequence[str],
    execute: Callable[[Sequence[str]], tuple[int, str]] = run_attempt,
) -> int:
    exit_code, output = execute(command)
    if exit_code == 0 or not is_known_stream_failure(output):
        return exit_code
    print(
        "::warning::Observed a known intermittent Web stream failure. "
        "Retrying the COMPLETE test command once; no tests are skipped "
        "and all assertions must pass.",
        flush=True,
    )
    exit_code, _ = execute(command)
    return exit_code


def main(arguments: Sequence[str]) -> int:
    command = list(arguments)
    if command and command[0] == "--":
        command.pop(0)
    if not command:
        print("Usage: retry_known_web_stream_flakes.py -- COMMAND [ARG ...]", file=sys.stderr)
        return 2
    exit_code = run_with_retry(command)
    return exit_code if exit_code >= 0 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
