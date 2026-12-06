ALTER TABLE not_null_parent ADD COLUMN named_value int;
ALTER TABLE not_null_parent ADD CONSTRAINT local_value_required NOT NULL named_value NO INHERIT;
CREATE TABLE not_null_later () INHERITS (not_null_parent);
