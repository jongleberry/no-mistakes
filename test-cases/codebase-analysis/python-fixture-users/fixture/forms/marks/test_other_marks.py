import pytest

pytestmark = pytest.mark.slow


@pytest.mark.usefixtures("tmp_path")
@pytest.mark.parametrize("total", [1, 2])
def test_other(total):
    assert total
