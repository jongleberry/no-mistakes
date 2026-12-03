CREATE SCHEMA seq_scope;
SET search_path = seq_scope, public;
CREATE TABLE counters (id bigint, other_id bigint);
CREATE SEQUENCE seq_scope.counter_seq OWNED BY counters.id;
ALTER SEQUENCE seq_scope.counter_seq OWNER TO CURRENT_USER;
ALTER SEQUENCE seq_scope.counter_seq OWNER TO CURRENT_ROLE;
ALTER SEQUENCE seq_scope.counter_seq OWNER TO SESSION_USER;
ALTER SEQUENCE seq_scope.counter_seq OWNER TO app_role;
ALTER SEQUENCE seq_scope.counter_seq OWNED BY seq_scope.counters.other_id;
ALTER SEQUENCE IF EXISTS missing_seq OWNED BY seq_scope.counters.id;
CREATE SEQUENCE IF NOT EXISTS seq_scope.counter_seq OWNED BY NONE;
CREATE TABLE same_name (id integer);
CREATE INDEX IF NOT EXISTS seq_scope_conflicting_idx ON same_name (id);
CREATE INDEX IF NOT EXISTS seq_scope_conflicting_idx ON counters (id);
CREATE TABLE seq_scope.explicit_identity (id bigint);
ALTER TABLE seq_scope.explicit_identity ALTER COLUMN id
    ADD GENERATED ALWAYS AS IDENTITY (SEQUENCE NAME seq_scope.explicit_identity_seq);
