CREATE FUNCTION eq_ci(varchar, varchar) RETURNS boolean LANGUAGE SQL IMMUTABLE
    AS 'SELECT lower($1::text) = lower($2::text)';
CREATE OPERATOR = (LEFTARG=varchar, RIGHTARG=varchar, FUNCTION=eq_ci);
