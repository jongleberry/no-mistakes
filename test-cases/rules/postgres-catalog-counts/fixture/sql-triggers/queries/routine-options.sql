CREATE FUNCTION cost_body() RETURNS integer LANGUAGE sql COST 100 AS '
FROBULATE jobs;
';
CREATE FUNCTION rows_body() RETURNS SETOF integer LANGUAGE plpgsql ROWS 12 AS $body$
BEGIN
  RETURN QUERY FROBULATE jobs;
END
$body$;
CREATE FUNCTION support_body() RETURNS integer LANGUAGE sql SUPPORT public.support_body_impl AS '
FROBULATE jobs;
';
CREATE FUNCTION invalid_cost() RETURNS integer LANGUAGE sql COST 'bad' AS 'SELECT 1;';
CREATE FUNCTION duplicate_cost() RETURNS integer LANGUAGE sql COST 100 COST 120 AS 'SELECT 1;';
CREATE PROCEDURE invalid_return_type() RETURNS integer LANGUAGE sql AS 'SELECT 1;';
CREATE FUNCTION missing_language() RETURNS integer AS 'SELECT 1;';
CREATE FUNCTION missing_body() RETURNS integer LANGUAGE sql;
CREATE FUNCTION nonliteral_body() RETURNS integer LANGUAGE sql AS implementation;
CREATE PROCEDURE invalid_cost_option() LANGUAGE sql COST 20 AS 'SELECT 1;';
CREATE FUNCTION invalid_support() RETURNS integer LANGUAGE sql SUPPORT 42 AS 'SELECT 1;';
CREATE FUNCTION invalid_bare_option() RETURNS integer LANGUAGE sql whatever AS 'SELECT 1;';
CREATE FUNCTION invalid_keyword_option() RETURNS integer LANGUAGE sql TABLE AS 'SELECT 1;';
CREATE FUNCTION custom_unicode_body() RETURNS integer LANGUAGE sql
AS U&'SELECT 1;-- comment!000AFROBULATE jobs;
FROBULATE queues;' UESCAPE '!';
CREATE FUNCTION invalid_unicode_escape() RETURNS integer LANGUAGE sql
AS U&'FROBULATE jobs; FROBULATE queues;' UESCAPE '+';
CREATE FUNCTION invalid_prefixed_continuation() RETURNS integer LANGUAGE sql
AS 'SELECT 1;'
E'SELECT 2;';
CREATE FUNCTION empty_unicode_escape() RETURNS integer LANGUAGE sql
AS U&'FROBULATE jobs;' UESCAPE '';
CREATE FUNCTION nonstring_unicode_escape() RETURNS integer LANGUAGE sql
AS U&'FROBULATE jobs;' UESCAPE 1;
CREATE FUNCTION invalid_unicode_sequence() RETURNS integer LANGUAGE sql
AS U&'FROBULATE !xyz;' UESCAPE '!';
CREATE FUNCTION multiline_escape_body() RETURNS integer LANGUAGE sql
AS E'SELECT 1;-- comment\nFROBULATE first_table;
FROBULATE second_table;
FROBULATE third_table;';
CREATE 42;
42;
