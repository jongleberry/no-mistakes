CREATE TABLE accounts (
    id integer,
    payload text,
    PRIMARY KEY (id) INCLUDE (payload)
);
