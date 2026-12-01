CREATE TABLE ordinary_people (id bigint, display_name text, enabled boolean);
CREATE VIEW view_people AS SELECT id, display_name, enabled FROM ordinary_people;
CREATE VIEW view_summary AS SELECT id, display_name, enabled FROM ordinary_people;
