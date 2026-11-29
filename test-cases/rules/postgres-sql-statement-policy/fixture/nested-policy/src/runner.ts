import { query, sql } from '@example.invalid/db';

export async function finishWidgets() {
  await query(sql`
    DO $$
    BEGIN
      COMMIT;
      COMMIT;
      ROLLBACK;
      ROLLBACK;
    END
    $$;
  `);
}
