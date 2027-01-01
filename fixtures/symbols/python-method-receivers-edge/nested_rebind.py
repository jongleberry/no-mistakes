class Other:
    def nested_total(self):
        return 2


class Outer:
    class Cart:
        def nested_total(self):
            return 1

    Cart = Other


def use():
    return Outer.Cart().nested_total()


if __name__ == "__main__":
    print("rebound nested class:", use())
