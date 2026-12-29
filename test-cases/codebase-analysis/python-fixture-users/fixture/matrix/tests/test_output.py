import pytest

available = pytest.mark.skipif(False, reason="requires a terminal")


@available
@pytest.mark.parametrize("number", [1, 2])
@pytest.mark.parametrize("stream", ["capsys", "capfd"])
def test_output(request, stream, number):
    """Check both capture mechanisms."""
    capture = request.getfixturevalue(stream)
    print(number)
    assert capture.readouterr().out == f"{number}\n"
