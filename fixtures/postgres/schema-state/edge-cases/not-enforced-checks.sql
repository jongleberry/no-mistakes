CREATE TABLE measurements (
    value integer CONSTRAINT inline_positive CHECK (value > 0) NOT ENFORCED,
    CONSTRAINT table_positive CHECK (value > 0) NOT ENFORCED,
    CONSTRAINT active_positive CHECK (value > 0)
);
