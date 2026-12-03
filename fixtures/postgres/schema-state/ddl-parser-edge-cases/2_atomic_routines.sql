CREATE TABLE parser_coverage.scores (amount integer);
CREATE FUNCTION parser_coverage.adjust(integer) RETURNS integer LANGUAGE sql RETURN $1 + 1;
CREATE FUNCTION parser_coverage.adjust(text) RETURNS integer LANGUAGE sql RETURN 0;
CREATE FUNCTION parser_coverage.add_score(amount integer) RETURNS integer LANGUAGE sql
BEGIN ATOMIC
    INSERT INTO parser_coverage.scores (amount) VALUES (parser_coverage.adjust($1::integer));
    SELECT $1;
END;
CREATE FUNCTION parser_coverage.get_score(amount integer) RETURNS integer LANGUAGE sql
BEGIN ATOMIC
    SELECT parser_coverage.adjust(amount::integer);
END;
