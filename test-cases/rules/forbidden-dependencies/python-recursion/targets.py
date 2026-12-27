import pebble as constructed
import pebble as via_global
import pebble as before
import pebble as via_closure
import pebble as untouched

def replace():
    global via_global
    via_global = None

def first():
    global before
    before = None

def change():
    global via_closure
    via_closure = None

def noop():
    pass

def inspect(n):
    global forward
    class Idle:
        def __init__(self):
            global untouched
            untouched = None
    class Active:
        def __init__(self):
            global constructed
            constructed = None
    if n:
        inspect(n - 1)
    else:
        Active()
        forward = replace
        forward()
        alias = first
        alias()
        callback = lambda: change()
        callback()
        [(alias := noop, callback := lambda: None) for _ in (1,)]
    return (constructed.count_glints(n), via_global.count_glints(n),
            before.count_glints(n), via_closure.count_glints(n), untouched.count_glints(n))
