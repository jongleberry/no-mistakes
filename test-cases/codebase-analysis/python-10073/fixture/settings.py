if DEBUG:
    LEVEL = "debug"
else:
    LEVEL = "info"

if DEBUG:
    LABEL = "debug"

try:
    MODE = "fast"
except Exception:
    MODE = "safe"

match DEBUG:
    case True:
        COLOR = "red"
    case _:
        COLOR = "blue"

for item in items:
    STATUS = "ready"


def configure():
    global SOURCE
    if DEBUG:
        SOURCE = "local"
    else:
        SOURCE = "remote"


configure()
