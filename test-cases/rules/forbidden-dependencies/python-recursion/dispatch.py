import pebble as decorated
import pebble as redirected
import pebble as annotated

def decorate(target):
    global decorated
    decorated = None
    return target

def replace():
    global redirected
    redirected = None

def mark():
    global annotated
    annotated = None

def inspect(n):
    class Marker:
        field: mark()
    def replace():
        pass
    def forward():
        global replace
        replace()
    if n:
        inspect(n - 1)
    else:
        @decorate
        def unused():
            pass
        forward()
    return decorated.count_glints(n), redirected.count_glints(n), annotated.count_glints(n)
