SELECT i.inhrelid FROM pg_catalog.pg_inherits i CROSS JOIN pg_catalog.pg_class c WHERE inhrelid = $1;
SELECT c.relname FROM pg_catalog.pg_inherits i CROSS JOIN pg_catalog.pg_class c WHERE relallfrozen = $1;
SELECT i.inhrelid FROM pg_catalog.pg_inherits i CROSS JOIN pg_catalog.pg_class c WHERE inhdetachpending = $1;
