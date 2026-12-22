import { query } from "@example/db";

async function if_cases() {
    if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        /* deadlock-safe: body work */
        log();
    }

    if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    } /* deadlock-safe: after closing brace */

    if (/* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }

    /* deadlock-safe: caller sorts keys */
    if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }
}

async function for_cases() {
    for (let i = 0; await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); i++) {
        /* deadlock-safe: body work */
        log(i);
    }

    for (let i = 0; await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); i++) {
        log(i);
    } /* deadlock-safe: after closing brace */

    for (let i = 0; /* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); i++) {
        log(i);
    }

    /* deadlock-safe: caller sorts keys */
    for (let i = 0; await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); i++) {
        log(i);
    }
}

async function for_of_cases() {
    for (const row of await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        /* deadlock-safe: body work */
        log(row);
    }

    for (const row of await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log(row);
    } /* deadlock-safe: after closing brace */

    for (const row of /* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log(row);
    }

    /* deadlock-safe: caller sorts keys */
    for (const row of await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log(row);
    }
}

async function for_in_cases() {
    for (const key in await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        /* deadlock-safe: body work */
        log(key);
    }

    for (const key in await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log(key);
    } /* deadlock-safe: after closing brace */

    for (const key in /* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log(key);
    }

    /* deadlock-safe: caller sorts keys */
    for (const key in await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log(key);
    }
}

async function while_cases() {
    while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        /* deadlock-safe: body work */
        log();
    }

    while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    } /* deadlock-safe: after closing brace */

    while (/* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }

    /* deadlock-safe: caller sorts keys */
    while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }
}

async function switch_cases() {
    switch (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        /* deadlock-safe: body work */
        default:
            log();
            break;
    }

    switch (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        default:
            log();
            break;
    } /* deadlock-safe: after closing brace */

    switch (/* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        default:
            log();
            break;
    }

    /* deadlock-safe: caller sorts keys */
    switch (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        default:
            log();
            break;
    }
}
