CREATE TABLE left_parent (
    id integer DEFAULT 1,
    CONSTRAINT same_bound CHECK (id >= 0),
    CONSTRAINT left_only CHECK (id <= 100) NO INHERIT
);
CREATE TABLE right_parent (
    id integer DEFAULT 2,
    CONSTRAINT same_bound CHECK (id >= 0)
);
CREATE TABLE merged_defaults (id integer DEFAULT NULL) INHERITS (left_parent, right_parent);
CREATE TABLE local_constraint (LIKE right_parent INCLUDING CONSTRAINTS) INHERITS (left_parent);

CREATE TABLE nested_spelling (
    id integer DEFAULT (1),
    CONSTRAINT same_bound CHECK ((id >= 0))
);
CREATE TABLE merged_spelling () INHERITS (left_parent, nested_spelling);
CREATE TABLE local_spelling (LIKE nested_spelling INCLUDING CONSTRAINTS) INHERITS (left_parent);

CREATE TABLE generated_parent (
    id bigint NOT NULL,
    amount integer,
    score integer GENERATED ALWAYS AS (amount + 1) STORED
);
CREATE TABLE attributes (
    id bigint GENERATED ALWAYS AS IDENTITY,
    amount integer DEFAULT 3
);
COMMENT ON COLUMN attributes.amount IS 'Copied comment';
CREATE TABLE generated_override (
    LIKE attributes INCLUDING IDENTITY INCLUDING COMMENTS INCLUDING DEFAULTS,
    score integer GENERATED ALWAYS AS (amount + 2) STORED
) INHERITS (generated_parent);
