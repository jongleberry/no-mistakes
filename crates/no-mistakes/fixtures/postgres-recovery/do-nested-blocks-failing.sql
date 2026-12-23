DO $$ BEGIN
  BEGIN
    INSERT INTO one VALUES (1);
    INSERT INTO one VALUES 1;
    INSERT INTO one VALUES (2);
  END;
  <<labelled>>
  BEGIN
    BEGIN
      INSERT INTO two VALUES 1;
    END;
  END labelled;
  INSERT INTO after_blocks VALUES (1);
END $$;
DO $$ BEGIN
  <<opening>>
  BEGIN
    INSERT INTO mismatched VALUES (1);
  END closing;
END $$;
SELECT 1;
