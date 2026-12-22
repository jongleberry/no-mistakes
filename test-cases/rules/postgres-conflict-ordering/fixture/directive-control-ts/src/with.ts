import { query } from "@example/db";

async function with_cases() {
    with (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        /* deadlock-safe: body work */
        log();
    }

    with (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    } /* deadlock-safe: after closing brace */

    with (/* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }

    /* deadlock-safe: caller sorts keys */
    with (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }

    with (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) log(); /* deadlock-safe: after unbraced with body */
}
