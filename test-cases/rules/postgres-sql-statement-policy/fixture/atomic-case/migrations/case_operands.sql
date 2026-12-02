CREATE FUNCTION symmetric_case() RETURNS void LANGUAGE SQL
BEGIN ATOMIC
  SELECT 'a' BETWEEN SYMMETRIC
    CASE left('a', 1) WHEN 'a' THEN 'a' ELSE 'b' END AND 'z';
  TRUNCATE symmetric_target;
END;

CREATE FUNCTION asymmetric_case() RETURNS void LANGUAGE SQL
BEGIN ATOMIC
  SELECT 'a' BETWEEN ASYMMETRIC
    CASE left('a', 1) WHEN 'a' THEN 'a' ELSE 'b' END AND 'z';
  TRUNCATE asymmetric_target;
END;

CREATE FUNCTION variadic_case() RETURNS void LANGUAGE SQL
BEGIN ATOMIC
  SELECT concat(VARIADIC
    CASE left('a', 1) WHEN 'a' THEN ARRAY['x'] ELSE ARRAY['y'] END::text[]);
  TRUNCATE variadic_target;
END;
