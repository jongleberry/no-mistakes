CREATE SCHEMA parser_coverage;
CREATE TYPE parser_coverage.phase AS ENUM ('pending', 'done');
ALTER TYPE parser_coverage.phase ADD VALUE IF NOT EXISTS 'pending';
ALTER TYPE parser_coverage.phase ADD VALUE 'running' AFTER 'pending';
ALTER TYPE parser_coverage.phase RENAME VALUE 'done' TO 'finished';
COMMENT ON TYPE parser_coverage.phase IS 'Lifecycle';

CREATE FUNCTION parser_coverage.make_phase(OUT state parser_coverage.phase)
LANGUAGE sql
RETURN 'pending'::parser_coverage.phase;

CREATE FUNCTION parser_coverage.score(IN amount numeric(10, 2), OUT label text)
LANGUAGE sql
RETURN amount::text;
COMMENT ON FUNCTION parser_coverage.score(IN gross numeric(10, 2), OUT result text) IS
    'Decimal '
    'score';

CREATE FUNCTION parser_coverage.score(IN amount text) RETURNS text
LANGUAGE sql
RETURN amount;
COMMENT ON FUNCTION parser_coverage.score(text) IS E'Quoted\nscore';
