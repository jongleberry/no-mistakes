class Pricing {
    int fee(int size, boolean urgent) {
        if (size > 0 && urgent) {
            return size > 10 ? 2 : 1;
        }
        return 0;
    }
}
