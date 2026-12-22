import { query } from "@example/db";

async function do_while_cases() {
    do {
        /* deadlock-safe: body work */
        log();
    } while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"));

    do {
        log();
        /* deadlock-safe: end of do body */
    } while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"));

    do /* deadlock-safe: unbraced do body */ log(); while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"));

    do {
        log();
    } while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")); /* deadlock-safe: caller sorts keys */

    do {
        log();
    } while (/* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"));

    /* deadlock-safe: caller sorts keys */
    do {
        log();
    } while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"));
}

async function else_and_else_if_cases(ready: boolean) {
    if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    } else {
        /* deadlock-safe: inside else body */
        log();
    }

    if (ready) {
        log();
        /* deadlock-safe: inside if body */
    } else if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }

    if (ready) {
        log();
    } else if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        /* deadlock-safe: inside else-if body */
        log();
    }

    if (ready) {
        log();
    } else if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    } else {
        /* deadlock-safe: inside else body */
        log();
    }

    /* deadlock-safe: above outer if */
    if (ready) {
        log();
    } else if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }

    if (ready) {
        log();
    }
    /* deadlock-safe: caller sorts keys */
    else if (
        ready &&
        await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
    ) {
        log();
    }

    if (ready) {
        log();
    } else if (/* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        log();
    }
}

async function case_body_cases(tag: unknown) {
    switch (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) {
        case 1:
            /* deadlock-safe: inside case body */
            log();
            break;
    }

    switch (tag) {
        case await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"):
            /* deadlock-safe: inside case body */
            log();
            break;
    }

    switch (tag) {
        case /* deadlock-safe: caller sorts keys */ await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"):
            log();
            break;
    }

    switch (tag) {
        /* deadlock-safe: caller sorts keys */
        case await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"):
            log();
            break;
    }
}

async function unbraced_and_callback_cases(ready: boolean, items: number[]) {
    if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) log(); /* deadlock-safe: after unbraced if */

    if (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"))
        /* deadlock-safe: leading unbraced if body */
        log();

    if (ready) log(); else await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller sorts keys */

    for (; await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); ) log(); /* deadlock-safe: after unbraced for */

    for (const row of await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) log(row); /* deadlock-safe: after unbraced for-of */

    for (const key in await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) log(key); /* deadlock-safe: after unbraced for-in */

    while (await query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")) log(); /* deadlock-safe: after unbraced while */

    await query(
        "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE",
        items.map((item) => {
            if (item > 0) {
                return item;
            }
            return 0;
        }),
    ); /* deadlock-safe: caller sorts keys */

    if (await query("SELECT id FROM accounts WHERE id = ANY($1) ORDER BY id FOR UPDATE")) {
        log();
    }
}
