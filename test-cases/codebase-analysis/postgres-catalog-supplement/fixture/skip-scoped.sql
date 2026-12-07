CREATE TABLE accounts (
    id bigint PRIMARY KEY,
    total_count bigint,
    joint_count bigint,
    CONSTRAINT accounts_total_count_check CHECK (total_count >= 0),
    CONSTRAINT accounts_joint_count_check CHECK (joint_count >= 0 AND id > 0)
);

CREATE TABLE orders (
    id uuid,
    bad_count bigint
);
