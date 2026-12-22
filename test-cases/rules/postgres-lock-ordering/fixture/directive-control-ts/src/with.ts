import { query } from "@example/db";

async function with_cases() {
    with (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        /* deadlock-safe: body work */
        log();
    }

    with (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    } /* deadlock-safe: after closing brace */

    with (/* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }

    /* deadlock-safe: caller sorts keys */
    with (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }

    with (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) log(); /* deadlock-safe: after unbraced with body */
}
