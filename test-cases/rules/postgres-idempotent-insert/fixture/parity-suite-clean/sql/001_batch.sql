-- 1. Guarded insert twin.
INSERT INTO quiet_items (id, label) VALUES (1, 'alpha') ON CONFLICT (id) DO NOTHING;

-- 2. Stable DO NOTHING control.
INSERT INTO quiet_items (id, label) VALUES (2, 'beta') ON CONFLICT (id) DO NOTHING;

-- 3. Convergent update twin.
INSERT INTO ledger_entries (id, raw_code, attempt_count)
VALUES (1, 5, 1)
ON CONFLICT (id) DO UPDATE SET attempt_count = EXCLUDED.attempt_count;

-- 4. Generated conflict key whose source column stays unchanged.
INSERT INTO ledger_entries (id, raw_code)
VALUES (2, 7)
ON CONFLICT (derived_key) DO UPDATE SET raw_code = ledger_entries.raw_code;

-- 5a & 5b. Partial predicate with stable literal INSERT value.
INSERT INTO ledger_entries (id, raw_code, note)
VALUES (3, 9, 'stable')
ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note
WHERE ledger_entries.note IS DISTINCT FROM EXCLUDED.note;

-- 6. Ordered multi-file trigger installation, dropped before use in 002_batch.sql.
CREATE TRIGGER timeline_guard BEFORE INSERT ON timeline_items
  FOR EACH ROW EXECUTE FUNCTION fn_timeline_guard();
