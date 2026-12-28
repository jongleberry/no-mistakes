def apply(patches):
    patches.setattr("redis_helper.get", lambda: 2)


def test_helper(monkeypatch):
    apply(monkeypatch)
