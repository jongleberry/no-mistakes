// no-mistakes-disable-file duplication -- legacy export copy
class DupFile
{
    public string FormatInvoice(string customer, int quantity, decimal unitPrice) {
        var subtotal = quantity * unitPrice;
        var label = customer.Trim().ToUpperInvariant();
        var tag = $"{label}:{quantity}";
        return $"{tag}={subtotal}";
    }
}
