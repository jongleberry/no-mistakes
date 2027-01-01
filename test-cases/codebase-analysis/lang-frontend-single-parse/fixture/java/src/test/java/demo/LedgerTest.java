package demo;

public final class LedgerTest extends LedgerBase {
    public void testTotal() {
        new Ledger().total(baseAmount());
    }
}
