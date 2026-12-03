ALTER INDEX IF EXISTS absent_idx RENAME TO renamed_absent_idx;
ALTER TABLE promoting_primary ADD PRIMARY KEY USING INDEX external_primary_idx;
ALTER TABLE promoting_unique ADD UNIQUE USING INDEX external_unique_idx;

DO $conditional$
BEGIN
  IF current_setting('schema_fixture.rename_primary', true) = 'on' THEN
    EXECUTE 'ALTER INDEX known_index_owner_pkey RENAME TO renamed_primary';
  END IF;
  IF current_setting('schema_fixture.rename_index', true) = 'on' THEN
    EXECUTE 'ALTER INDEX standalone_index RENAME TO renamed_standalone';
  END IF;
END
$conditional$;
