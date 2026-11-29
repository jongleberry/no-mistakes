CREATE EXTENSION citext;
CREATE TABLE accounts (name citext PRIMARY KEY);
INSERT INTO accounts VALUES ('Alice');

INSERT INTO accounts VALUES ('alice')
ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.name;

CREATE TABLE prices (amount numeric PRIMARY KEY);
INSERT INTO prices VALUES (1.0);

INSERT INTO prices VALUES (1.00)
ON CONFLICT (amount) DO UPDATE SET amount = EXCLUDED.amount;
