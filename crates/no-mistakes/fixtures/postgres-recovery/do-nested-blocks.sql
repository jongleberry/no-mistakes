DO $$ BEGIN
  BEGIN
    INSERT INTO one VALUES (1);
  END;
END $$;
DO $$ BEGIN
  BEGIN
    INSERT INTO first VALUES (1);
  END;
  BEGIN
    INSERT INTO second VALUES (1);
  END;
  INSERT INTO after_both VALUES (1);
END $$;
DO $$ BEGIN
  INSERT INTO before_outer VALUES (1);
  <<outer_block>>
  BEGIN
    BEGIN
      INSERT INTO deepest VALUES (1);
    END;
    INSERT INTO middle VALUES (1);
  END outer_block;
  INSERT INTO after_labelled VALUES (1);
END $$;
DO 'BEGIN BEGIN DELETE FROM quoted; END; END';
DO $$ BEGIN BEGIN INSERT INTO commented VALUES (1); END /* done */; END $$;
DO $$ BEGIN
  BEGIN
    INSERT INTO beside_raise VALUES (1);
  END;
  RAISE NOTICE 'done';
END $$;
SELECT 1;
