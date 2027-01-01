class DupLines
{
    // no-mistakes-disable-next-line duplication -- shared validation
    public bool ValidateOrder(string orderId, int itemCount, decimal totalAmount) {
        var hasId = !string.IsNullOrWhiteSpace(orderId);
        var hasItems = itemCount > 0;
        var hasAmount = totalAmount > 0m;
        return hasId & hasItems & hasAmount;
    }

    delegate void GapCallback();

    public string BuildLedger(string account, long entryNumber, long balanceCents) { // no-mistakes-disable-line duplication -- shared ledger
        var prefix = account.ToLowerInvariant();
        var key = $"{prefix}-{entryNumber}";
        var entry = $"{key}={balanceCents}";
        return entry;
    }

    record GapRecord(string Code);

    public decimal ComputeTax(decimal gross, decimal rate, decimal discount) {
        var taxable = gross - discount;
        var tax = taxable * rate;
        var net = taxable + tax;
        return net;
    }
}
