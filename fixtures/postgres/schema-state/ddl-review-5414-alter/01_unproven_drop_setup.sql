CREATE TABLE inferred AS SELECT 1 AS discard, 2 AS keep;
CREATE SEQUENCE discarded_owner OWNED BY inferred.discard;
CREATE SEQUENCE retained_owner OWNED BY inferred.keep;
CREATE FUNCTION observe_update() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RETURN NEW;
END;
$$;
CREATE TRIGGER discarded_trigger AFTER UPDATE OF discard ON inferred
    FOR EACH ROW EXECUTE FUNCTION observe_update();
CREATE POLICY discarded_policy ON inferred USING (discard > 0);
CREATE POLICY retained_policy ON inferred USING (keep > 0);
ALTER TABLE inferred ENABLE ROW LEVEL SECURITY;
CREATE TABLE unrelated_guard (id int);
CREATE POLICY independent_policy ON unrelated_guard USING (id > 0);
CREATE TABLE sequence_only AS SELECT 1 AS discard;
CREATE SEQUENCE dropped_without_cascade OWNED BY sequence_only.discard;

CREATE TABLE inherited_only AS SELECT 1 AS discard;
CREATE TABLE inherited_keeps_column () INHERITS (inherited_only);
CREATE SEQUENCE retained_after_only OWNED BY inherited_keeps_column.discard;
