CREATE PROCEDURE update_widgets() LANGUAGE SQL
BEGIN ATOMIC
  ALTER TABLE widgets ADD COLUMN note text;
  ALTER TABLE widgets * ADD COLUMN archived boolean;
END;

DO $$
DECLARE rec record;
BEGIN
  FOR rec IN SELECT 1 LOOP
    CREATE PROCEDURE update_loop_widgets() LANGUAGE SQL
    BEGIN ATOMIC
      ALTER TABLE widgets ADD COLUMN processed boolean;
    END;
  END LOOP;
END $$;
