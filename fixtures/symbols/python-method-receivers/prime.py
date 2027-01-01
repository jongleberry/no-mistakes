from cart import Cart


class PrimeCart(Cart):
    def total_again(self):
        return self.total()
