import { sql } from "@example/db";
import type { TransactionQuery } from "@example/db/types";

export function search(query: TransactionQuery) {
  query(sql`SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
    WHERE (l.kind = 'print' AND EXISTS (
      SELECT 1 FROM books x WHERE x.id = l.book
        AND x.withdrawn IS NULL AND x.replaced_by IS NULL
    )) OR (l.kind = 'map' AND EXISTS (
      SELECT 1 FROM maps m WHERE m.id = l.other
    ))`);

  // An overlapping label cannot exclude a joined book.
  query(sql`SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
    WHERE (l.kind = 'print' AND EXISTS (
      SELECT 1 FROM books x WHERE x.id = l.book
        AND x.withdrawn IS NULL AND x.replaced_by IS NULL
    )) OR (l.kind IN ('print', 'map') AND EXISTS (
      SELECT 1 FROM maps m WHERE m.id = l.other
    ))`);

  // The second probe reads another book.
  query(sql`SELECT b.id FROM loans l LEFT JOIN books b ON b.id = l.book
    WHERE (l.kind = 'print' AND EXISTS (
      SELECT 1 FROM books x WHERE x.id = l.book
        AND x.withdrawn IS NULL AND x.replaced_by IS NULL
    )) OR (l.kind = 'map' AND EXISTS (
      SELECT 1 FROM books x WHERE x.id = l.other
        AND x.withdrawn IS NULL AND x.replaced_by IS NULL
    ))`);
}
