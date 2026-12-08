CREATE TABLE accounts (
    id bigint PRIMARY KEY
);
CREATE UNIQUE INDEX accounts_id_uidx ON accounts (id);
