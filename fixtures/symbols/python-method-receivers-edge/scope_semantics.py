from cart import Cart


class Other:
    def total(self):
        return 2


def walrus_comprehension():
    cart = Cart()
    [(cart := Other()) for _ in [0]]
    return cart.total()


def variadic(*items: Cart):
    return items.total()


def keyword_only(*, self):
    return self.total()


def variadic_self(*self):
    return self.total()


def type_param_default[T = Cart().total()]():
    return 0


if __name__ == "__main__":
    print("walrus comprehension:", walrus_comprehension())
    print("type parameter default:", type_param_default.__type_params__[0].__default__)
