DO $$
BEGIN
  IF true THEN
    RETURN;
    ALTER TABLE arm_ret ADD COLUMN dead int;
  ELSE
    ALTER TABLE arm_ret ADD COLUMN live int;
  END IF;
  ALTER TABLE arm_ret ADD COLUMN after_if int;
END $$;
