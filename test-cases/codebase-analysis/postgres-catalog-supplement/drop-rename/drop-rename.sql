DROP TABLE legacy_unqualified;
CREATE TABLE active_old (id bigint PRIMARY KEY);
ALTER TABLE active_old RENAME TO active_new;
DROP TABLE recreated_tbl;
ALTER TABLE active_new RENAME TO recreated_tbl;
