COPY public.imports ("ExternalId", payload) FROM '/tmp/imports.csv';
COPY public.exports (key, payload) TO STDOUT;
COPY public.whole_export TO STDOUT;
SELECT CAST(payload AS app.payload_type[]) FROM app.messages;
SELECT 1 FROM app.parent NATURAL LEFT JOIN app.child;
SELECT 1 FROM app.parent RIGHT JOIN (app.child JOIN app.child_detail USING (detail_key)) USING (parent_key);
CREATE FUNCTION app.sql_reader() RETURNS integer LANGUAGE SQL AS 'SELECT count(message_id) FROM app.messages';
CREATE FUNCTION app.sql_escaped() RETURNS integer AS E'SELECT count(import_id) FROM public.imports' LANGUAGE SQL;
CREATE FUNCTION app.dollar_reader() RETURNS integer LANGUAGE SQL AS $$ SELECT count(export_id) FROM public.exports $$;
COPY public.whole_import FROM STDIN;
imported
\.
