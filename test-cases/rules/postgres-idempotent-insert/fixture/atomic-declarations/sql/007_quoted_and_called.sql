CREATE FUNCTION fn_audit() RETURNS void LANGUAGE SQL AS $$ INSERT INTO foo (id) VALUES (1) $$;
SELECT fn_audit();
