DO $$ BEGIN
  IF COLLATION FOR ((SELECT lower(payload) FROM jobs)) IS NOT NULL THEN NULL; END IF;
  IF COLLATION FOR ('local'::text) IS NOT NULL THEN NULL; END IF;
  IF COLLATION FOR ((SELECT upper(payload) FROM jobs)) IS NOT NULL THEN CREATE TABLE guarded_collation_action(id int); END IF;
END $$;
