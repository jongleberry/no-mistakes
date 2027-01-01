import api


def pick(name):
    return getattr(api, name)
