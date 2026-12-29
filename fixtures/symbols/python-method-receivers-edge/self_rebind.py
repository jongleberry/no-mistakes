class SelfRebind:
    def total(self):
        return 1

    def use(self, other):
        self = other
        return self.total()

    def stable(self):
        return self.total()


from cart import Cart


class StaticSelf(Cart):
    @staticmethod
    def use(self):
        return self.total()


class ClassSelf(Cart):
    @classmethod
    def use(self):
        return self.total()
