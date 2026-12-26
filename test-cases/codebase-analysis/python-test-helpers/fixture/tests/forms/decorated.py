def with_fixture(fn):
    return fn


@with_fixture
def test_wrapped():
    assert True
