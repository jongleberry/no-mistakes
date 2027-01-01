class DupPeers
{
    public string FormatInvoice(string customer, int quantity, decimal unitPrice) {
        var subtotal = quantity * unitPrice;
        var label = customer.Trim().ToUpperInvariant();
        var tag = $"{label}:{quantity}";
        return $"{tag}={subtotal}";
    }

    enum FirstMarker { Alpha }

    public bool ValidateOrder(string orderId, int itemCount, decimal totalAmount) {
        var hasId = !string.IsNullOrWhiteSpace(orderId);
        var hasItems = itemCount > 0;
        var hasAmount = totalAmount > 0m;
        return hasId & hasItems & hasAmount;
    }

    struct SecondMarker { int Kind; }

    public string BuildLedger(string account, long entryNumber, long balanceCents) {
        var prefix = account.ToLowerInvariant();
        var key = $"{prefix}-{entryNumber}";
        var entry = $"{key}={balanceCents}";
        return entry;
    }

    interface IThirdMarker { }

    public decimal ComputeTax(decimal gross, decimal rate, decimal discount) {
        var taxable = gross - discount;
        var tax = taxable * rate;
        var net = taxable + tax;
        return net;
    }
}
