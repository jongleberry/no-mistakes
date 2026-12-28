import os
import pytest
from proj import deco


def retry(fn, times):
    return fn


if os.getenv("OFFLINE"):
    def test_guarded():
        pytest.skip("wrapped")

    test_guarded = deco(test_guarded)


def test_settings():
    pytest.skip("wrapped")


test_settings = retry(test_settings, times=3)


def test_control():
    pytest.skip("wrapped")
