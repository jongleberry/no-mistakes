class SelfRebind:
    def total(self):
        return 1

    def use(self, other):
        self = other
        return self.total()

    def stable(self):
        return self.total()
