import pebble as captured
import pebble as starred
import pebble as rest
import pebble as caught
import pebble as nested

def inspect(value):
    global captured, starred, rest, caught
    def change():
        global nested
        nested = None
    def forward():
        change()
    if value:
        inspect(None)
    else:
        try:
            match value:
                case [captured, *starred]:
                    pass
                case {**rest}:
                    pass
        except Exception as caught:
            pass
        forward()
    return (captured.count_glints(1), starred.count_glints(2),
            rest.count_glints(3), caught.count_glints(4), nested.count_glints(5))
