import pebble as tiles
import pebble as other

def clear_other():
    global other
    other = None

def replace():
    global tiles
    import pebble as tiles
    tiles = None

def inspect(n):
    global other
    def unrelated():
        clear_other()
    class Marker:
        def replace(self):
            pass
    if n:
        inspect(n - 1)
    else:
        replace()
    return tiles.count_glints(n), other.count_glints(n)
