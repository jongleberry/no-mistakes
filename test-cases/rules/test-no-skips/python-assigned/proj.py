def deco(fn):
    return fn


def configured(**options):
    return deco


def choose(first, second):
    return first
