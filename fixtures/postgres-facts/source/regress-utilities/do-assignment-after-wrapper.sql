DO $$ DECLARE exception integer; result integer; BEGIN exception := 1; result := abs(-1); END $$;
DO $$ DECLARE result integer; BEGIN result := abs(-3); IF true THEN null; END LOOP; result := abs(-2); END $$;
