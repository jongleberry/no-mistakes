CREATE TABLE accounts (
    id bigint PRIMARY KEY,
    email text NOT NULL
);
CREATE TABLE deferred_accounts (
    id bigint,
    PRIMARY KEY (id) DEFERRABLE INITIALLY DEFERRED
);
