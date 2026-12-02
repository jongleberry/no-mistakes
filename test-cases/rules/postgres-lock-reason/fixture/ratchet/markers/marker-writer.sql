-- writer: prevents: duplicate claims
-- writer: missing competing writer
SELECT pg_advisory_lock(1);

-- writer: writer: job worker; prevents: duplicate claims
SELECT pg_advisory_lock(2);
