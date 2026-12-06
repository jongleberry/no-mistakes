CREATE TABLE parent (
    id integer NOT NULL,
    amount integer,
    CONSTRAINT amount_check CHECK (amount > 0),
    CONSTRAINT local_check CHECK (id > 0) NO INHERIT
);
CREATE TABLE child (
    id integer NOT NULL,
    amount integer,
    CONSTRAINT amount_check CHECK (amount > 0)
);
ALTER TABLE child INHERIT parent;
ALTER TABLE child NO INHERIT parent;
ALTER TABLE parent DROP COLUMN amount;
