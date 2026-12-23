DO $$ BEGIN
  BEGIN
    INSERT INTO guarded VALUES (1);
  EXCEPTION WHEN unique_violation THEN
    BEGIN
      INSERT INTO handled VALUES (1);
    END;
  END;
  INSERT INTO after_guarded VALUES (1);
END $$;
DO $$ BEGIN
  <<inner_block>>
  BEGIN
    BEGIN
      UPDATE deepest SET a = 1;
    EXCEPTION WHEN others THEN NULL;
    END;
    UPDATE middle SET a = 1;
  END inner_block;
  RAISE NOTICE 'done';
END $$;
DO $$ BEGIN
  DECLARE total int;
  BEGIN
    INSERT INTO declared VALUES (1);
  END;
END $$;
SELECT 1;
