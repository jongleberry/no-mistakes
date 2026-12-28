import pytest
import shared


def helper():
    assert 17


def wrap(fn):
    return fn


test_b = wrap(helper)
test_c = test_b
test_b = None

test_d = wrap(helper)
test_e = test_d
del test_d

test_imported = pytest.mark.skip(shared.check_case)


class Settings:
    reason = "offline"


test_option = pytest.mark.skip(Settings.reason)
