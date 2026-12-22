import { query } from "@example/db";

export class BatchAbove {
    /* deadlock-safe: caller orders batch keys */
    rows =
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

export class BatchSame {
    /* deadlock-safe: caller orders batch keys */ rows =
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

export class BatchInside {
    rows =
      query(/* deadlock-safe: caller orders batch keys */ "SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

export class BatchAfter {
    rows =
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE"); /* deadlock-safe: caller orders batch keys */
}

export class BatchGap {
    /* deadlock-safe: caller orders batch keys */

    rows =
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}

export class BatchComment {
    /* deadlock-safe: caller orders batch keys */
    // Keep the batch together.
    rows =
      query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE");
}
