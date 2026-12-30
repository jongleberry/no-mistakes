package demo

class LedgerTest : LedgerBase() {
    fun testTotal() {
        Ledger().total(baseAmount())
    }
}
