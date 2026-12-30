from cart import Cart


def register(_value):
    return lambda value: value


def class_decorator(value):
    return lambda cls: cls


def defaulted(value=Cart().total()):
    return value


@register(Cart().total())
def decorated():
    pass


@class_decorator(Cart().total())
class Decorated:
    pass


class Keyword(metaclass=type if register(Cart().total()) else type):
    pass


def annotation_for(_value):
    return Cart


def base_for(_value):
    return Cart


def annotated(value: annotation_for(Cart().total())):
    return value


class BaseArgument(base_for(Cart().total())):
    pass


lambda_default = lambda value=Cart().total(): value
