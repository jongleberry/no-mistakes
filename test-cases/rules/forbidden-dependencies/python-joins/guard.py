_ready = False

def init():
    global _ready
    if _ready:
        return
    _ready = True

init()
init()
