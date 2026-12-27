import pebble as early
import pebble as outside
import pebble as eager
import pebble as untouched

def replace():
    global early
    early = None

def clear():
    global outside
    outside = None

def mark():
    global eager
    eager = None

def hidden():
    global untouched
    untouched = None

def inspect(n):
    if n:
        inspect(n - 1)
    else:
        class Marker:
            replace()
            def replace():
                pass
        [clear for clear in (1,)]
        {hidden() for hidden in (lambda: 1,)}
        {i: mark() for i in (1,)}
        clear()
    return early.count_glints(n), outside.count_glints(n), eager.count_glints(n), untouched.count_glints(n)
