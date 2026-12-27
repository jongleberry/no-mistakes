__all__ = ["patch"]


def patch(target):
    return lambda fn: fn
