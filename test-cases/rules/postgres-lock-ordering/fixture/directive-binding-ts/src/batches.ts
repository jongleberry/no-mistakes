import { query } from "@example/db";
function batches() {
    /* deadlock-safe: writer serializes batches */
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    /* deadlock-safe: writer serializes batches */
    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    /* deadlock-safe: writer serializes batches */
    const pair = [query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"), query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")];

    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: writer serializes batches */

    query(/* deadlock-safe: writer serializes batches */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    query("/* deadlock-safe: writer serializes batches */ SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    /* deadlock-safe: writer serializes batches */
    const run = () => {
        query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
    };

    /* deadlock-safe: writer serializes batches */

    query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    /* deadlock-safe: writer serializes batches */
    query(runtimeSql);
    query(runtimeSql);

    /* deadlock-safe: writer serializes batches */
    const nested = () => query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    query(
        /* deadlock-safe: caller sorts keys */
        "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");

    const others = [query(/* deadlock-safe: caller sorts keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"), query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")];
}
