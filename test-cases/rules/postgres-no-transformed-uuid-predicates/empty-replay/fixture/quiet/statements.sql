SELECT id FROM jobs WHERE id = $1;
SELECT oid FROM pg_class WHERE lower(relname) = $1;
