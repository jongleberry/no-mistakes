-- lock-reason: prevents: a; writer: b
SELECT id FROM a FOR UPDATE; SELECT id FROM b FOR UPDATE;
SELECT '-- lock-reason: prevents: fake; writer: fake', $$-- lock-reason: prevents: f; writer: w$$ FROM c FOR UPDATE;
/* outer /* nested */ lock-reason: prevents: nested; writer: worker */
SELECT id FROM d FOR UPDATE;
-- lock-reason: prevents: stale; writer: old

SELECT id FROM e FOR UPDATE;
SELECT id FROM f FOR UPDATE; SELECT id FROM g FOR UPDATE -- lock-reason: prevents: g; writer: wg
