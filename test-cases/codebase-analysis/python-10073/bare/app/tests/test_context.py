def test_context(monkeypatch):
    with monkeypatch.context() as patches:
        patches.setattr("redis_context.get", lambda: 2)
