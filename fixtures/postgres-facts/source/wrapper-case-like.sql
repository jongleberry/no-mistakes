CREATE FUNCTION atomic_case_like() RETURNS integer LANGUAGE sql
BEGIN ATOMIC
  SELECT 'a' LIKE CASE left('a', 1)
    WHEN 'a' THEN 'a' ELSE 'b' END || '%';
  SELECT 42;
END;
