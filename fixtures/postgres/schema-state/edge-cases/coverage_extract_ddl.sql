CREATE TABLE extraction_parent (
  id integer PRIMARY KEY
);

CREATE TABLE extraction_child (
  parent_id integer REFERENCES extraction_parent (id) DEFERRABLE,
  flag varbit NULL,
  description varchar,
  CHECK (extraction_child.parent_id > 0)
);
ALTER TABLE extraction_child OWNER TO CURRENT_USER;

CREATE SEQUENCE extraction_owned OWNED BY extraction_child.parent_id;
CREATE SEQUENCE extraction_unowned OWNED BY NONE;
