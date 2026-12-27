import pebble as defaulted
import pebble as explicit
import pebble as iterated
import pebble as anonymous
import pebble as untouched

def replace():
    global defaulted
    defaulted = None

def change():
    global explicit
    explicit = None

def mark():
    global iterated
    iterated = None

def reset():
    global anonymous
    anonymous = None

def idle():
    global untouched
    untouched = None

def inspect(n):
    def forward(callback=replace):
        callback()
    def unused(callback=idle):
        callback()
    if n:
        inspect(n - 1)
    else:
        forward()
        forward(callback=change)
        forward(lambda: reset())
        [invoke() for invoke in (mark,)]
    return (defaulted.count_glints(n), explicit.count_glints(n), iterated.count_glints(n),
            anonymous.count_glints(n), untouched.count_glints(n))
