DO $body$
BEGIN
  WHILE EXISTS (SELECT 1) LOOP
    CREATE PROCEDURE clear_from_loop() LANGUAGE SQL
    BEGIN ATOMIC
      DROP TABLE protected;
    END;
    EXIT;
  END LOOP;
END
$body$;
