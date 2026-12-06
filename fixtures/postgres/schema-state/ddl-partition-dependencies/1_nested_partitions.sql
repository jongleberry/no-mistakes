CREATE TABLE accounts (id integer PRIMARY KEY);
CREATE TABLE stock (
    id integer NOT NULL,
    region integer NOT NULL,
    account_id integer,
    code text,
    payload text,
    CONSTRAINT id_range CHECK (id > 0),
    CONSTRAINT account_fk FOREIGN KEY (account_id) REFERENCES accounts (id)
) PARTITION BY LIST (region);
CREATE INDEX stock_lookup ON stock (lower(code), (id + 1)) INCLUDE (payload)
WHERE payload IS NOT NULL;
CREATE FUNCTION touch_stock() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RETURN NEW;
END;
$$;
CREATE TRIGGER touch BEFORE UPDATE ON stock FOR EACH ROW EXECUTE FUNCTION touch_stock();

CREATE TABLE regional_stock (
    id integer NOT NULL,
    region integer NOT NULL,
    account_id integer,
    code text,
    payload text,
    CONSTRAINT id_range CHECK (id > 0),
    CONSTRAINT local_account_fk FOREIGN KEY (account_id) REFERENCES accounts (id)
) PARTITION BY RANGE (id);
CREATE TABLE warehouse PARTITION OF regional_stock FOR VALUES FROM (0) TO (100);
ALTER TABLE stock ATTACH PARTITION regional_stock FOR VALUES IN (1);
