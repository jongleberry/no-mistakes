class Status: pass
__all__ = ["Status"]

def hide():
    global __all__
    __all__ = []

hide()
