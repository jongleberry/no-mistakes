-- variables named lock must not hide the statements after them
DO $$ DECLARE lock boolean := true; BEGIN IF lock THEN INSERT INTO foo (id) VALUES (3); END IF; END $$;
DO $$ DECLARE lock int; BEGIN lock := 1; INSERT INTO foo (id) VALUES (lock); END $$;
DO $$ DECLARE lock int := 1; BEGIN IF (CASE WHEN true THEN lock ELSE 0 END) = 1 THEN DELETE FROM foo; INSERT INTO foo (id) VALUES (4); END IF; END $$;
