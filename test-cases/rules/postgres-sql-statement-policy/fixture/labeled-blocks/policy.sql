DO $$
<<namespace_setup>> BEGIN
  CREATE SCHEMA reporting;
END namespace_setup;
$$;

DO $$
<<versioned>> BEGIN
  CREATE EXTENSION pg_trgm VERSION '1.6';
END versioned;
$$;

DO $$
<<unversioned>> BEGIN
  CREATE EXTENSION pg_trgm;
END unversioned;
$$;
