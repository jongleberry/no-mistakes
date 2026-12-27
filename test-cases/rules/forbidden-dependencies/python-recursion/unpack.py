import pebble as direct
import pebble as tail
import pebble as choice
import pebble as untouched

def replace():
    global direct
    direct = None

def change():
    global tail
    tail = None

def select():
    global choice
    choice = None

def idle():
    global untouched
    untouched = None

def inspect(n):
    if n:
        inspect(n - 1)
    else:
        forward, = (replace,)
        forward()
        [unused, *middle, (last,)] = [idle, *(idle, (lambda: change(),))]
        last()
        chosen = (alias := select) if n else (select or select)
        chosen()
    return (direct.count_glints(n), tail.count_glints(n),
            choice.count_glints(n), untouched.count_glints(n))
