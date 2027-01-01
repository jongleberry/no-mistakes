class Base:
    def price(self):
        return 1

    def quote(self):
        return self.price()

    def pending(self):
        return 0


class Middle(Base):
    def preview(self):
        return self.price()
