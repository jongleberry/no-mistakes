from pytest import MonkeyPatch


def test_class_context():
    with MonkeyPatch.context() as patches:
        patches.setattr("redis_class_context.get", lambda: 2)
