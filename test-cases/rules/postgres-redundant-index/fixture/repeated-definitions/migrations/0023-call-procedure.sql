CREATE PROCEDURE remove_call_rebuild() LANGUAGE plpgsql AS $$
BEGIN
    DROP FUNCTION call_rebuild();
END;
$$;
