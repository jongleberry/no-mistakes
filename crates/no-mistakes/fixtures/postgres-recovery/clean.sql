SELECT a FROM t WHERE b = 1;
SELECT ';' FROM t WHERE b = $q$ ; $q$; -- ; comment
DELETE /* ; */ FROM next_one;
SELECT a FROM t WHERE b = sql_placeholder_1;
INSERT INTO t (a) VALUES (1) ON CONFLICT (a) DO UPDATE SET a = 1;
COPY t (a) FROM stdin;
1;2
\.
CREATE FUNCTION f() RETURNS void LANGUAGE sql BEGIN ATOMIC
  SELECT a FROM t WHERE b = 1;
  DELETE FROM inside;
END;
DO $$ BEGIN
  IF x THEN SELECT a FROM t; ELSE DELETE FROM in_else; END IF;
END $$;
BEGIN;
DELETE FROM next_one;
END;
