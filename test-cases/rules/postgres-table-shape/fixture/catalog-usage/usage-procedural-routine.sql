CREATE FUNCTION app.pl_reader() RETURNS integer LANGUAGE plpgsql AS $body$
DECLARE result integer;
BEGIN
    SELECT count(export_id) INTO result FROM public.exports;
    RETURN result;
END;
$body$;
