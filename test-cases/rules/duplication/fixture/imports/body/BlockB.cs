namespace Example.Invoices {
    class BlockB {
        int SumAmounts(int[] amounts) {
            int result = 0;
            for (int index = 0; index < amounts.Length; index++) {
                result += amounts[index];
            }
            return result;
        }
    }
}
