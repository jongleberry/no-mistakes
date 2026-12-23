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
DO $$ BEGIN BEGIN INSERT INTO unterminated VALUES (1); END END $$;
DO $$ BEGIN
  <<labelled>>
  BEGIN
    INSERT INTO unterminated_label VALUES (1);
  END labelled
END $$;
DO $$ BEGIN
  BEGIN
    INSERT INTO unterminated_handler VALUES (1);
  EXCEPTION WHEN others THEN NULL;
  END
END $$;
DO $$ BEGIN
  BEGIN
    BEGIN
      INSERT INTO unterminated_inner VALUES (1);
    END
  END;
END $$;
SELECT 1;
