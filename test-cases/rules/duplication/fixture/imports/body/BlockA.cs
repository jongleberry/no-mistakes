namespace Example.Orders {
    class BlockA {
        int SumItems(int[] values) {
            int total = 0;
            for (int i = 0; i < values.Length; i++) {
                total += values[i];
            }
            return total;
        }
    }
}
