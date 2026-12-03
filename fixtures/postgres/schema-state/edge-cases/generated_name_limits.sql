CREATE SEQUENCE aaaaaaaaaaaaaaaaaaaaaaaaaaaaa_bbbbbbbbbbbbbbbbbbbbbbbbbbbbb_seq;
CREATE TABLE name_limit_parent (id integer PRIMARY KEY);
CREATE TABLE aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb serial REFERENCES name_limit_parent (id) CHECK (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb > 0));
