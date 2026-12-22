-- Row-security policies covering PUBLIC, named, and mixed-case roles, plus omitted and distinct predicates.
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'nm_test_rls_reader') THEN
    CREATE ROLE nm_test_rls_reader NOLOGIN;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'NmTestRlsWriter') THEN
    CREATE ROLE "NmTestRlsWriter" NOLOGIN;
  END IF;
END
$$;

CREATE SCHEMA rls_details_demo;
SET search_path = rls_details_demo, pg_catalog;

CREATE TABLE records (
  id bigint PRIMARY KEY,
  tenant_id integer NOT NULL,
  deleted_at timestamptz
);

ALTER TABLE records ENABLE ROW LEVEL SECURITY;
ALTER TABLE records FORCE ROW LEVEL SECURITY;

CREATE POLICY public_select ON records
  FOR SELECT TO PUBLIC
  USING (tenant_id > 0);

CREATE POLICY reader_insert ON records
  FOR INSERT TO nm_test_rls_reader
  WITH CHECK (tenant_id > 0);

CREATE POLICY "Mixed.Policy" ON records
  FOR UPDATE TO "NmTestRlsWriter", nm_test_rls_reader
  USING (tenant_id = 1)
  WITH CHECK (tenant_id = 2);

CREATE POLICY omitted_predicates ON records
  FOR ALL TO nm_test_rls_reader;

CREATE POLICY default_public_delete ON records
  FOR DELETE
  USING (deleted_at IS NULL);

CREATE TABLE no_policies (
  id bigint PRIMARY KEY
);
