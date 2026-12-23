DO $$ BEGIN
  FOR i IN 1..2 LOOP
    INSERT INTO looped VALUES (1);
  END LOOP;
  BEGIN
    INSERT INTO beside_loop VALUES (1);
  END;
END $$;
DO $$ BEGIN
  IF ready THEN
    INSERT INTO first_in_branch VALUES (1);
    BEGIN
      INSERT INTO later_in_branch VALUES (1);
    END;
  END IF;
END $$;
DO $$ BEGIN
  CREATE PROCEDURE inside_do() LANGUAGE sql BEGIN ATOMIC
    SELECT 1;
  END;
END $$;
SELECT 1;
