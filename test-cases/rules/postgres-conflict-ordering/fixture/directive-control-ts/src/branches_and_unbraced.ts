import { query } from "@example/db";

async function do_while_cases() {
    do {
        /* deadlock-safe: body work */
        log();
    } while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"));

    do {
        log();
        /* deadlock-safe: end of do body */
    } while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"));

    do /* deadlock-safe: unbraced do body */ log(); while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"));

    do {
        log();
    } while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")); /* deadlock-safe: caller sorts keys */

    do {
        log();
    } while (/* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"));

    /* deadlock-safe: caller sorts keys */
    do {
        log();
    } while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"));
}

async function else_and_else_if_cases(ready: boolean) {
    if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    } else {
        /* deadlock-safe: inside else body */
        log();
    }

    if (ready) {
        log();
        /* deadlock-safe: inside if body */
    } else if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }

    if (ready) {
        log();
    } else if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        /* deadlock-safe: inside else-if body */
        log();
    }

    if (ready) {
        log();
    } else if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    } else {
        /* deadlock-safe: inside else body */
        log();
    }

    /* deadlock-safe: above outer if */
    if (ready) {
        log();
    } else if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }

    if (ready) {
        log();
    }
    /* deadlock-safe: caller sorts keys */
    else if (
        ready &&
        await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")
    ) {
        log();
    }

    if (ready) {
        log();
    } else if (/* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        log();
    }
}

async function case_body_cases(tag: unknown) {
    switch (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) {
        case 1:
            /* deadlock-safe: inside case body */
            log();
            break;
    }

    switch (tag) {
        case await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"):
            /* deadlock-safe: inside case body */
            log();
            break;
    }

    switch (tag) {
        case /* deadlock-safe: caller sorts keys */ await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"):
            log();
            break;
    }

    switch (tag) {
        /* deadlock-safe: caller sorts keys */
        case await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"):
            log();
            break;
    }
}

async function unbraced_and_callback_cases(ready: boolean, items: number[]) {
    if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) log(); /* deadlock-safe: after unbraced if */

    if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"))
        /* deadlock-safe: leading unbraced if body */
        log();

    if (ready) log(); else await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); /* deadlock-safe: caller sorts keys */

    for (; await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); ) log(); /* deadlock-safe: after unbraced for */

    for (const row of await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) log(row); /* deadlock-safe: after unbraced for-of */

    for (const key in await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) log(key); /* deadlock-safe: after unbraced for-in */

    while (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING")) log(); /* deadlock-safe: after unbraced while */

    await query(
        "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING",
        items.map((item) => {
            if (item > 0) {
                return item;
            }
            return 0;
        }),
    ); /* deadlock-safe: caller sorts keys */

    if (await query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ORDER BY i.id ON CONFLICT (id) DO NOTHING")) {
        log();
    }
}
