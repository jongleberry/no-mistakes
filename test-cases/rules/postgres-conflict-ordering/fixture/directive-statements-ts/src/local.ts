import { query } from "@example/db";

class Ledger {
    /* deadlock-safe: caller orders batch keys */
    @tracked
    rows = query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

schedule(() => {
    /* deadlock-safe: caller orders batch keys */
    query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
});

async function separateReasons() {
    /* deadlock-safe: caller orders batch keys */
    query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING", [await query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")]);
}
