import { query } from "@example/db";

export class BatchAbove {
    /* deadlock-safe: caller orders batch keys */
    rows =
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

export class BatchSame {
    /* deadlock-safe: caller orders batch keys */ rows =
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

export class BatchInside {
    rows =
      query(/* deadlock-safe: caller orders batch keys */ "INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

export class BatchAfter {
    rows =
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING"); /* deadlock-safe: caller orders batch keys */
}

export class BatchGap {
    /* deadlock-safe: caller orders batch keys */

    rows =
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}

export class BatchComment {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    rows =
      query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING");
}
