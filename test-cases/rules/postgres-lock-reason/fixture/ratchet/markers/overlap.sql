-- note::: prevents: double claims; writer: job worker
SELECT pg_advisory_lock(1);
