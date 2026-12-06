CREATE TABLE reordered (
    old_col int,
    new_col int,
    CONSTRAINT replace_key UNIQUE (old_col)
);
ALTER TABLE reordered
    ADD CONSTRAINT replace_key UNIQUE (new_col),
    DROP CONSTRAINT replace_key;
