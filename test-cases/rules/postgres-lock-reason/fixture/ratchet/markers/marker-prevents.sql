-- prevents: writer: job worker
-- prevents: missing explanation
SELECT pg_advisory_lock(1);

-- prevents: prevents: duplicate claims; writer: job worker
SELECT pg_advisory_lock(2);
