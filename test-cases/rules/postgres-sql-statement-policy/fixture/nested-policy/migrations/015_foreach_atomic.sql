DO $body$
DECLARE value integer;
BEGIN
  FOREACH value IN ARRAY ARRAY(SELECT 1) LOOP
    CREATE PROCEDURE clear_from_array() LANGUAGE SQL
    BEGIN ATOMIC
      DROP TABLE protected;
    END;
  END LOOP;
END
$body$;
