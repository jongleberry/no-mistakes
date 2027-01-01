def outer_factory():
    class Outer:
        class Cart:
            def local_total(self):
                return 1

    return Outer.Cart().local_total()


if __name__ == "__main__":
    print("local nested class:", outer_factory())
