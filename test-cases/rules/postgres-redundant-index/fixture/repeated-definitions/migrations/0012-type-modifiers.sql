CREATE OR REPLACE FUNCTION bit_signature(bit(8)) RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
CREATE FUNCTION bit_signature(bit varying(4)) RETURNS int LANGUAGE sql AS $$ SELECT 3 $$;
