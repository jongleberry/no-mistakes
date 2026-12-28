from . import alternate
from . import sub


class Setup(object):
    sub = alternate


def setup(value=(other := alternate), callback=lambda arg=None: (sub := arg)):
    global sub
    sub = alternate
