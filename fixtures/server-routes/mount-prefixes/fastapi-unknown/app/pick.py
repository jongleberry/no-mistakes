from app import users


def pick(name):
    return getattr(users, name)
