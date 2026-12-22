import { query } from "@example/db";

async function if_cases() {
    if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        /* deadlock-safe: body work */
        log();
    }

    if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    } /* deadlock-safe: after closing brace */

    if (/* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }

    /* deadlock-safe: caller sorts keys */
    if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }
}

async function for_cases() {
    for (let i = 0; await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); i++) {
        /* deadlock-safe: body work */
        log(i);
    }

    for (let i = 0; await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); i++) {
        log(i);
    } /* deadlock-safe: after closing brace */

    for (let i = 0; /* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); i++) {
        log(i);
    }

    /* deadlock-safe: caller sorts keys */
    for (let i = 0; await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); i++) {
        log(i);
    }
}

async function for_of_cases() {
    for (const row of await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        /* deadlock-safe: body work */
        log(row);
    }

    for (const row of await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log(row);
    } /* deadlock-safe: after closing brace */

    for (const row of /* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log(row);
    }

    /* deadlock-safe: caller sorts keys */
    for (const row of await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log(row);
    }
}

async function for_in_cases() {
    for (const key in await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        /* deadlock-safe: body work */
        log(key);
    }

    for (const key in await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log(key);
    } /* deadlock-safe: after closing brace */

    for (const key in /* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log(key);
    }

    /* deadlock-safe: caller sorts keys */
    for (const key in await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log(key);
    }
}

async function while_cases() {
    while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        /* deadlock-safe: body work */
        log();
    }

    while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    } /* deadlock-safe: after closing brace */

    while (/* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }

    /* deadlock-safe: caller sorts keys */
    while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }
}

async function switch_cases() {
    switch (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        /* deadlock-safe: body work */
        default:
            log();
            break;
    }

    switch (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        default:
            log();
            break;
    } /* deadlock-safe: after closing brace */

    switch (/* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        default:
            log();
            break;
    }

    /* deadlock-safe: caller sorts keys */
    switch (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        default:
            log();
            break;
    }
}
