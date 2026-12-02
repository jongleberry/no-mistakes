SELECT DISTINCT proname
FROM pg_catalog.pg_proc
WHERE pronamespace = 'pg_catalog'::regnamespace AND prokind = 'f'
ORDER BY proname;
