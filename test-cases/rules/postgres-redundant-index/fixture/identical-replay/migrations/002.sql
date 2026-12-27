CREATE TABLE split (
  id bigint PRIMARY KEY,
  slug text UNIQUE,
  code text,
  UNIQUE (code)
);
CREATE INDEX split_id ON split (id);
CREATE INDEX split_slug ON split (slug);
CREATE INDEX split_code ON split (code);
ALTER TABLE split ADD COLUMN
  serial_num bigint UNIQUE;
CREATE INDEX split_num ON split (serial_num);

CREATE TABLE IF NOT EXISTS guarded (id bigint PRIMARY KEY);
CREATE INDEX guarded_id ON guarded (id);
CREATE TABLE altered (id bigint);
ALTER TABLE IF EXISTS altered ADD PRIMARY KEY (id);
CREATE INDEX altered_id ON altered (id);
CREATE TABLE unchanged (id bigint);
CREATE TABLE IF NOT EXISTS unchanged (id bigint PRIMARY KEY);
CREATE INDEX unchanged_id ON unchanged (id);

CREATE TABLE changed (id bigint PRIMARY KEY, legacy int, owner bigint,
    CONSTRAINT owner_fk FOREIGN KEY (owner) REFERENCES split (id));
ALTER TABLE changed DROP COLUMN legacy;
ALTER TABLE changed DROP CONSTRAINT owner_fk;
CREATE INDEX changed_id ON changed (id);

CREATE TABLE backwards (id bigint);
CREATE UNIQUE INDEX backwards_uniq ON backwards (id DESC);
CREATE INDEX backwards_id ON backwards (id);
