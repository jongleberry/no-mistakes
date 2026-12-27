import pebble as via_method
import pebble as via_lambda
import pebble as untouched

def replace():
    global via_method
    via_method = None

def change():
    global via_lambda
    via_lambda = None

def uncalled():
    global untouched
    untouched = None

def inspect(n):
    if n:
        inspect(n - 1)
    else:
        class Marker:
            def replace():
                pass
            def forward():
                replace()
            forward()
        idle = lambda: uncalled()
        forward = lambda: change()
        alias = forward
        alias()
    return via_method.count_glints(n), via_lambda.count_glints(n), untouched.count_glints(n)
