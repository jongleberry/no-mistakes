class Café:
    def unicode_total(self):
        return 1


def use(cart: "Café"):
    return cart.unicode_total()


if __name__ == "__main__":
    print("unicode quoted annotation:", use(Café()))
