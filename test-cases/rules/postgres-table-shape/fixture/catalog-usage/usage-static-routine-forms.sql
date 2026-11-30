CREATE FUNCTION app.named_c_function() RETURNS integer AS '/usr/lib/postgresql/no_mistakes_demo', 'demo' LANGUAGE C;
CREATE FUNCTION app.atomic_reader() RETURNS bigint LANGUAGE SQL
BEGIN ATOMIC
    SELECT count(atomic_id) FROM app.atomic_rows;
END;
CREATE FUNCTION app.return_expression() RETURNS integer LANGUAGE SQL
RETURN (SELECT expression_id FROM app.expression_rows LIMIT 1);
