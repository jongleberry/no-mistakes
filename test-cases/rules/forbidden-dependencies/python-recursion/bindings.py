import pebble as looped
import pebble as rebound
import pebble as annotated
import pebble as argument
import pebble as untouched

def change():
    global looped
    looped = None

def update():
    global rebound
    rebound = None

def replace():
    global annotated
    annotated = None

def mark():
    global argument
    argument = None

def idle():
    global untouched
    untouched = None

def inspect(n):
    forward = lambda: None
    def switch():
        nonlocal forward
        forward = update
    def invoke(callback=idle):
        callback()
    if n:
        inspect(n - 1)
    else:
        switch()
        forward()
        for target in (change,):
            target()
        class Marker:
            replace: object
            replace()
        [invoke(mark) for _ in (1,)]
    return (looped.count_glints(n), rebound.count_glints(n), annotated.count_glints(n),
            argument.count_glints(n), untouched.count_glints(n))
