CREATE TABLE not_null_parent (id int);
CREATE TABLE not_null_existing () INHERITS (not_null_parent);
CREATE TABLE not_null_existing_leaf () INHERITS (not_null_existing);
CREATE TABLE nullability_merged (inline_value int) INHERITS (not_null_parent);
ALTER TABLE IF EXISTS public.not_null_parent *
    ADD COLUMN inline_value int NOT NULL NO INHERIT,
    ADD COLUMN inherited_value int NOT NULL;
CREATE TABLE later_direct () INHERITS (not_null_parent);
CREATE TABLE later_descendant () INHERITS (not_null_existing);
CREATE TABLE inline_only_parent (id int);
ALTER TABLE ONLY public.inline_only_parent
    ADD COLUMN inline_value int NOT NULL NO INHERIT,
    ADD COLUMN inherited_value int NOT NULL;
CREATE TABLE later_only () INHERITS (inline_only_parent);
