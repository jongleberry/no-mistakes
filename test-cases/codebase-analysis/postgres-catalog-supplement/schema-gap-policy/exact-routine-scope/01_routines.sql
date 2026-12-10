CREATE SCHEMA warehouse;
CREATE TYPE warehouse.stock_state AS ENUM ('available', 'reserved');
CREATE FUNCTION public.stock_limit(max_items integer) RETURNS integer LANGUAGE sql RETURN 10;

DO $migration$
BEGIN
    IF current_setting('app.raise_stock_limit', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION public.stock_limit(max_items integer) RETURNS integer LANGUAGE sql RETURN 20';
    END IF;
END
$migration$;
