import { query } from "@example/db";

async function callback_above() {
    /* deadlock-safe: caller orders batch keys */
    schedule(async () => {
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async function callback_same() {
    /* deadlock-safe: caller orders batch keys */ schedule(async () => {
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async function callback_inside() {
    schedule(async () => {
      query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async function callback_after() {
    schedule(async () => {
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    }); /* deadlock-safe: caller orders batch keys */
}

async function callback_gap() {
    /* deadlock-safe: caller orders batch keys */

    schedule(async () => {
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}

async function callback_comment() {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    schedule(async () => {
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
    });
}
