CREATE SCHEMA a;
CREATE SCHEMA b;
CREATE SCHEMA c;
CREATE SCHEMA d;
CREATE DOMAIN a.quantity AS integer;
-- The deployment provisions b.quantity outside the migrations selected for replay.
CREATE DOMAIN c.quantity AS integer;
CREATE DOMAIN d.quantity AS integer;

DO $$
BEGIN
    IF current_setting('app.drop_quantity', true) = 'on' THEN
        EXECUTE 'DROP DOMAIN a.quantity';
    END IF;
END;
$$;

CREATE TABLE public.uses_external (
    amount integer CHECK (amount >= 0 AND amount::b.quantity IS NOT NULL)
);
CREATE TABLE public.uses_shadowed (
    amount integer CHECK (amount >= 0 AND amount::d.quantity IS NOT NULL)
);

SET search_path TO a, b, c, d, public;
DROP DOMAIN quantity CASCADE;
