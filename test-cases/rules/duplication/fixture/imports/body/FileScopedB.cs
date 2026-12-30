namespace Example.Billing;

class FileScopedB {
    int Compute(int price, int discount) {
        var total = 0;
        if (price > discount) {
            total += price - discount;
        }
        return total;
    }
}
