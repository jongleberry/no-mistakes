DO $$ BEGIN
  IF ready THEN
    BEGIN
      INSERT INTO then_block VALUES (1);
    END;
  ELSE
    BEGIN
      INSERT INTO else_block VALUES 1;
    END;
  END IF;
END $$;
DO $$ BEGIN
  FOR i IN 1..2 LOOP
    BEGIN
      INSERT INTO looped VALUES (1);
    END;
  END LOOP;
  DELETE FROM after_loop;
END $$;
SELECT 1;
