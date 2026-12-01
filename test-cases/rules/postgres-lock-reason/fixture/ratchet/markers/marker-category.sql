BEGIN ISOLATION LEVEL SERIALIZABLE;
-- category: prevents: duplicate claims; writer: job retry; category: ux
SELECT id FROM jobs FOR UPDATE;
SELECT id FROM jobs FOR UPDATE;
COMMIT;
