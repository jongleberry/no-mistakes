from functools import wraps

import pytest

available = pytest.mark.skipif(False, reason="requires a terminal")

if hasattr(pytest, "mark"):
    def available(test):
        @wraps(test)
        def wrapped(request, source):
            return test(request, "warehouse")

        return wrapped


@available
@pytest.mark.parametrize("source", ["capsys"])
def test_output(request, source):
    value = request.getfixturevalue(source)
    assert value == 7
