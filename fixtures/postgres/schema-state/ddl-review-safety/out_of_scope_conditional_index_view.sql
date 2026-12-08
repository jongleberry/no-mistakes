CREATE TABLE audit.t (id integer);
CREATE VIEW public.v AS SELECT id FROM audit.t;
DO $$
BEGIN
  IF current_setting('application_name') = 'change_fields' THEN
    EXECUTE 'CREATE INDEX t_id_idx ON audit.t (id)';
  END IF;
END $$;
