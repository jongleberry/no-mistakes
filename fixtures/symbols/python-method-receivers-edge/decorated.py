def replace_class(cls):
    class Replacement:
        def decorated_total(self):
            return 2

    return Replacement


@replace_class
class DecoratedCart:
    def decorated_total(self):
        return 1


def use_class():
    return DecoratedCart().decorated_total()


def replace_method(method):
    return lambda self: 2


class MethodDecorated:
    @replace_method
    def decorated_total(self):
        return 1


def use_method():
    return MethodDecorated().decorated_total()


if __name__ == "__main__":
    print("decorated class:", use_class())
    print("decorated method:", use_method())
