import os
from contextlib import nullcontext


def test_a():
    assert 19


if __name__ == "__main__":
    runner = test_a

if os.getenv("RUN_TEST"):
    alternate = test_a

try:
    selected = test_a
except Exception:
    fallback = test_a

with nullcontext():
    callback = test_a
