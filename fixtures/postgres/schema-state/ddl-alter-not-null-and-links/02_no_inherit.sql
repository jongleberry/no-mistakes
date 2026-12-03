CREATE TABLE mandatory (id int NOT NULL);
CREATE TABLE optional (id int);
CREATE TABLE orphaned () INHERITS (mandatory, optional);
CREATE TABLE still_mandatory (id int NOT NULL);
CREATE TABLE retained () INHERITS (mandatory, still_mandatory);

ALTER TABLE orphaned NO INHERIT mandatory;
ALTER TABLE retained NO INHERIT mandatory;
ALTER TABLE optional ALTER COLUMN id DROP NOT NULL;
ALTER TABLE still_mandatory ALTER COLUMN id DROP NOT NULL;
