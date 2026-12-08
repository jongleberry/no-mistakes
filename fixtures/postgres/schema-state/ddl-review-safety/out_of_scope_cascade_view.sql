CREATE TABLE audit.t (id integer);
CREATE VIEW public.v AS SELECT id FROM audit.t;
DO $$
BEGIN
  IF current_setting('application_name') = 'change_fields' THEN
    EXECUTE 'ALTER TABLE audit.t DROP COLUMN id CASCADE';
  END IF;
END $$;
