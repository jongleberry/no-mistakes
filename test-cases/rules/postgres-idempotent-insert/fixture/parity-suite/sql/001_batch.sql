-- 1. Unguarded insert.
INSERT INTO quiet_items (id, label) VALUES (1, 'alpha');

-- 2. Stable DO NOTHING control.
INSERT INTO quiet_items (id, label) VALUES (2, 'beta') ON CONFLICT (id) DO NOTHING;

-- 3. Non-convergent counter update.
INSERT INTO ledger_entries (id, raw_code, attempt_count)
VALUES (1, 5, 1)
ON CONFLICT (id) DO UPDATE SET attempt_count = ledger_entries.attempt_count + 1;

-- 4. Generated conflict key whose source column is reassigned.
INSERT INTO ledger_entries (id, raw_code)
VALUES (2, 7)
ON CONFLICT (derived_key) DO UPDATE SET raw_code = EXCLUDED.raw_code;

-- 5a. Partial predicate with stable literal INSERT value suppresses AFTER UPDATE trigger.
INSERT INTO ledger_entries (id, raw_code, note)
VALUES (3, 9, 'stable')
ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note
WHERE ledger_entries.note IS DISTINCT FROM EXCLUDED.note;

-- 5b. Partial predicate with non-stable DEFAULT INSERT value still re-fires AFTER UPDATE trigger.
INSERT INTO ledger_entries (id, raw_code, note)
VALUES (4, 11, DEFAULT)
ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note
WHERE ledger_entries.note IS DISTINCT FROM EXCLUDED.note;

-- 6. Ordered multi-file trigger installation.
CREATE TRIGGER timeline_guard BEFORE INSERT ON timeline_items
  FOR EACH ROW EXECUTE FUNCTION fn_timeline_guard();
