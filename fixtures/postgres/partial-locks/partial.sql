SELECT id FROM samples FOR UPDATE;
CREATE FUNCTION sample_guard() RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM samples FOR SHARE;
END $$;
SELECT lock_sample(7);
SELECT 'FOR UPDATE lock_sample(8)';
SELECT FROM WHERE;
