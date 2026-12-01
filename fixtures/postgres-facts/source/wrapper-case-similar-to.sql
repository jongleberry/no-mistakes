CREATE FUNCTION atomic_case_similar_to() RETURNS integer LANGUAGE sql
BEGIN ATOMIC
  SELECT 'a' SIMILAR TO CASE left('a', 1)
    WHEN 'a' THEN 'a' ELSE 'b' END || '%';
  SELECT 42;
END;
