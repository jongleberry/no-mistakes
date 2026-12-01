CALL remove_call_rebuild();
CREATE FUNCTION call_rebuild() RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
