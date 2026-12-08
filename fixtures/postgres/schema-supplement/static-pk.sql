CREATE TABLE accounts (
    id bigint PRIMARY KEY,
    email text NOT NULL
);
CREATE UNIQUE INDEX accounts_email_idx ON accounts (email);
CREATE TABLE deferred_accounts (
    id bigint,
    PRIMARY KEY (id) DEFERRABLE INITIALLY DEFERRED
);
