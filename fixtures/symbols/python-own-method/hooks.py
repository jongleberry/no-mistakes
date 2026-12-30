from missing_package import External


class Hook:
    def __getattribute__(self, name):
        return super().__getattribute__(name)


class Guarded(Hook, External):
    def guarded(self):
        return 1

    def read(self):
        return self.guarded()


class Factory:
    def __new__(cls):
        return object()


class Product(Factory, External):
    def value(self):
        return 1
