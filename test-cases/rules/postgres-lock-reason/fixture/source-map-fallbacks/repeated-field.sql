-- writer: writer: isolated; writer: prevents: duplicate claim; writer: competing worker
SELECT pg_advisory_lock(1);
