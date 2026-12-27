def test_monkeypatch(monkeypatch):
    monkeypatch.setattr("redis_monkeypatch.get", lambda: 2)
