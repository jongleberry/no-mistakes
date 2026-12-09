VACUUM (PARALLEL -1) topics;
DO $$ BEGIN RAISE no_such_condition; END $$;
DO $$ DECLARE n integer; BEGIN GET DIAGNOSTICS n = NO_SUCH_ITEM; END $$;
DO $$ BEGIN RAISE division_by_zero; END $$;
DO $$ DECLARE n integer; BEGIN GET DIAGNOSTICS n = ROW_COUNT; END $$;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT 1 loop FROM topics; END $$;
