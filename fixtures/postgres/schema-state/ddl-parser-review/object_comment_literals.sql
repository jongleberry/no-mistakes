CREATE TABLE comment_subject (id integer);
CREATE FUNCTION comment_audit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TRIGGER dollar_trigger AFTER INSERT ON comment_subject EXECUTE FUNCTION comment_audit();
CREATE TRIGGER joined_trigger AFTER INSERT ON comment_subject EXECUTE FUNCTION comment_audit();
CREATE POLICY dollar_policy ON comment_subject USING (true);
CREATE POLICY joined_policy ON comment_subject USING (true);
COMMENT ON TRIGGER dollar_trigger ON comment_subject IS $audit$Dollar-quoted trigger$audit$;
COMMENT ON TRIGGER joined_trigger ON comment_subject IS 'Joined '
 'trigger';
COMMENT ON POLICY dollar_policy ON comment_subject IS $$Dollar-quoted policy$$;
COMMENT ON POLICY joined_policy ON comment_subject IS 'Joined '
 'policy';
