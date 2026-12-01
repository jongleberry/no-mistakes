CREATE PROCEDURE similar_to_case_atomic() LANGUAGE SQL
BEGIN ATOMIC
  SELECT 'a' SIMILAR TO CASE left('a', 1)
    WHEN 'a' THEN 'a' ELSE 'b' END || '%';
  TRUNCATE target;
END;

DO $$
DECLARE rec record;
BEGIN
  FOR rec IN SELECT (SELECT 1 AS loop) LOOP
    CREATE PROCEDURE loop_alias_atomic() LANGUAGE SQL
    BEGIN ATOMIC
      DROP TABLE protected;
    END;
  END LOOP;
END $$;
