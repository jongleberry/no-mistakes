from shop import redis as store


def test_connect():
    assert store.connect("redis://localhost")
