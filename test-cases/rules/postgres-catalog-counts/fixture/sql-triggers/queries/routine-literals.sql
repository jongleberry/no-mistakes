CREATE FUNCTION escaped_body() RETURNS integer LANGUAGE sql AS E'FROBULATE jobs;';
CREATE FUNCTION unicode_body() RETURNS integer LANGUAGE sql AS U&'FROBULATE jobs;';
CREATE FUNCTION continued_body() RETURNS integer LANGUAGE sql AS 'SELECT 1;'
'FROBULATE jobs;';
CREATE FUNCTION duplicate_language() RETURNS integer LANGUAGE sql LANGUAGE sql AS 'SELECT 1;';
CREATE OR REPLACE FUNCTION ignored_language() RETURNS integer LANGUAGE internal AS 'int4abs';
CREATE FUNCTION atomic_body() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION unrelated_symbol() RETURNS integer LANGUAGE c AS 'library', 'symbol';
CREATE FUNCTION escaped_newline() RETURNS integer LANGUAGE sql AS E'SELECT 1;\nFROBULATE jobs;';
CREATE FUNCTION mixed_newlines() RETURNS integer LANGUAGE sql AS E'SELECT 1;\n
SELECT 2;
FROBULATE jobs;';
CREATE FUNCTION unicode_newline() RETURNS integer LANGUAGE sql AS U&'SELECT 1;\000AFROBULATE jobs;';
