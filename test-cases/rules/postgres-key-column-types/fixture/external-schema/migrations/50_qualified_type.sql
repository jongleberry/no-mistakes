CREATE TABLE accounts (
    id private.account_id PRIMARY KEY,
    active account_flag,
    states account_state[],
    retries retry_count
);
