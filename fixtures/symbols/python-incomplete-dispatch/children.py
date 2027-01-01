import external
from bases import CatalogView, ChargeView, ProductView


class Discount(CatalogView):
    def price(self):
        return 0


class Refund(ChargeView):
    def price(self):
        return 0


class Special(ProductView, external.Mixin):
    def price(self):
        return 0


class Local:
    def label(self):
        return "local"

    def show(self):
        return self.label()


class Middle(Local):
    pass


class Mixed(external.Mixin, Middle):
    pass
