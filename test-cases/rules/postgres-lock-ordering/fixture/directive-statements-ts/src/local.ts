import { query } from "@example/db";

class Ledger {
    /* deadlock-safe: caller orders batch keys */
    @tracked
    rows = query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

schedule(() => {
    /* deadlock-safe: caller orders batch keys */
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
});

async function separateReasons() {
    /* deadlock-safe: caller orders batch keys */
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE", [await query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")]);
}
