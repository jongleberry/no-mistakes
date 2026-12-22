-- 7. Trigger created in 001_batch.sql fires on INSERT in 002_batch.sql.
INSERT INTO timeline_items (id, payload)
VALUES (1, 'first')
ON CONFLICT (id) DO NOTHING;

-- 8. Nested literal EXECUTE inside a DO block.
DO $$
BEGIN
  EXECUTE $outer$
    DO $inner$
    BEGIN
      EXECUTE 'INSERT INTO quiet_items (id, label) VALUES (3, ''nested'')';
    END
    $inner$;
  $outer$;
END
$$;

-- 9a. Quoted table + quoted BEFORE INSERT trigger function.
INSERT INTO "Order Items" ("Id", "RawValue", "Memo")
VALUES (1, 10, 'initial')
ON CONFLICT ("Id") DO NOTHING;

-- 9b. Quoted generated arbiter + quoted source column assignment.
INSERT INTO "Quoted Ledger" ("Id", "RawValue", "Memo")
VALUES (1, 10, 'initial')
ON CONFLICT ("DerivedKey") DO UPDATE SET "RawValue" = EXCLUDED."RawValue";
