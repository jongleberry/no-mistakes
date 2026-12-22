-- 7. Trigger dropped before INSERT in 002_batch.sql.
DROP TRIGGER timeline_guard ON timeline_items;

INSERT INTO timeline_items (id, payload)
VALUES (1, 'first')
ON CONFLICT (id) DO NOTHING;

-- 8. Nested literal EXECUTE with ON CONFLICT DO NOTHING.
DO $$
BEGIN
  EXECUTE $outer$
    DO $inner$
    BEGIN
      EXECUTE 'INSERT INTO quiet_items (id, label) VALUES (3, ''nested'') ON CONFLICT (id) DO NOTHING';
    END
    $inner$;
  $outer$;
END
$$;

-- 9a. Quoted table with allowlisted BEFORE UPDATE trigger only.
INSERT INTO "Order Items" ("Id", "RawValue", "Memo")
VALUES (1, 10, 'initial')
ON CONFLICT ("Id") DO UPDATE SET "Memo" = EXCLUDED."Memo";

-- 9b. Quoted generated arbiter leaving source column unchanged.
INSERT INTO "Quoted Ledger" ("Id", "RawValue", "Memo")
VALUES (1, 10, 'initial')
ON CONFLICT ("DerivedKey") DO UPDATE SET "RawValue" = "Quoted Ledger"."RawValue";
