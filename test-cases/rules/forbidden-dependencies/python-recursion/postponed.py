from __future__ import annotations
import pebble as tiles

def replace():
    global tiles
    tiles = None

def inspect(n):
    if n:
        inspect(n - 1)
    else:
        def helper() -> replace():
            pass
    return tiles.count_glints(n)
