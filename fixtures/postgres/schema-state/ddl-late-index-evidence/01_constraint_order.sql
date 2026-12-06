CREATE TABLE promotion_first (id int);
CREATE UNIQUE INDEX promotion_first_idx ON promotion_first (id);
ALTER TABLE ONLY promotion_first
    ADD CONSTRAINT promotion_first_pk PRIMARY KEY USING INDEX promotion_first_idx,
    ALTER COLUMN id DROP NOT NULL;

CREATE TABLE drop_first (id int);
CREATE UNIQUE INDEX drop_first_idx ON drop_first (id);
ALTER TABLE ONLY drop_first
    ALTER COLUMN id DROP NOT NULL,
    ADD CONSTRAINT drop_first_pk PRIMARY KEY USING INDEX drop_first_idx;

CREATE TABLE required_owner (id int NOT NULL);
CREATE TABLE explicit_pk () INHERITS (required_owner);
CREATE TABLE promoted_pk () INHERITS (required_owner);
ALTER TABLE explicit_pk ADD PRIMARY KEY (id);
CREATE UNIQUE INDEX promoted_pk_key ON promoted_pk (id);
ALTER TABLE promoted_pk ADD CONSTRAINT promoted_constraint PRIMARY KEY USING INDEX promoted_pk_key;
ALTER TABLE explicit_pk DROP CONSTRAINT explicit_pk_pkey;
ALTER TABLE promoted_pk DROP CONSTRAINT promoted_constraint;
ALTER TABLE required_owner ALTER COLUMN id DROP NOT NULL;

CREATE TABLE synthesized_pk (id int);
ALTER TABLE synthesized_pk ADD PRIMARY KEY (id);
ALTER TABLE synthesized_pk DROP CONSTRAINT synthesized_pk_pkey;
