from .deps import current_user


def list_users():
    return [current_user()]
