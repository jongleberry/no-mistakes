CREATE SCHEMA glaze;
CREATE MATERIALIZED VIEW public.glaze_sample AS SELECT 1 AS id;
CREATE INDEX glazes_pkey ON public.glaze_sample (id);
DO $$
BEGIN
    IF current_setting('fixture.move_sample', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.glaze_sample SET SCHEMA glaze';
    END IF;
END;
$$;

CREATE TABLE glaze.glazes (id bigint PRIMARY KEY, pigment text);
ALTER TABLE glaze.glazes ADD CONSTRAINT glazes_pkey2 UNIQUE (pigment);
ALTER TABLE glaze.glazes RENAME CONSTRAINT glazes_pkey2 TO glazes_pigment_key;
