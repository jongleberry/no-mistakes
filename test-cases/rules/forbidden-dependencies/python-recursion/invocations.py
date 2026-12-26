import pebble as assigned
import pebble as direct
import pebble as consumed
import pebble as dormant

def replace():
    global assigned
    assigned = None

def update():
    global direct
    direct = None

def change():
    global consumed
    consumed = None

def idle():
    global dormant
    dormant = None

def inspect(n):
    forward = lambda callback: callback()
    if n:
        inspect(n - 1)
    else:
        forward(replace)
        (lambda callback: callback())(update)
        for _ in (change() for item in (1,)):
            pass
        pending = (idle() for item in (1,))
    return (assigned.count_glints(n), direct.count_glints(n),
            consumed.count_glints(n), dormant.count_glints(n))
