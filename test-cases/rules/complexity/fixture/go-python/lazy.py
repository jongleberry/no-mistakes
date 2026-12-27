from __future__ import annotations

def outer(flag):
    def nested(x: (int if flag else str)) -> (str if flag else int):
        return x
    return nested

def with_default(flag):
    def nested(x: int = 1 if flag else 2):
        return x
    return nested
