CREATE TABLE unknown_pk_table (
  id uuid DEFAULT uuidv7(),
  created_at timestamptz DEFAULT now()
);
DO $$
DECLARE
  target_table text := 'unknown_pk_table';
BEGIN
  EXECUTE format('ALTER TABLE %I ADD PRIMARY KEY (id)', target_table);
END $$;
