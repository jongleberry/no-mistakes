_tiles = {}

def clear_tiles():
    global _tiles
    _tiles = {}

def count_glints(n):
    if n:
        return count_glints(n - 1)
    return _tiles.get(n)
