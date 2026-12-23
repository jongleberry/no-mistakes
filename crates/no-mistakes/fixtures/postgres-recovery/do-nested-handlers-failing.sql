DO $$ BEGIN
  BEGIN
    INSERT INTO guarded VALUES 1;
    INSERT INTO guarded VALUES (2);
  EXCEPTION WHEN others THEN NULL;
  END;
  INSERT INTO after_guarded VALUES (1);
END $$;
DO $$ BEGIN
  DECLARE total int;
  BEGIN
    INSERT INTO declared VALUES 1;
  END;
END $$;
SELECT 1;
