CREATE DOMAIN account_id AS uuid;
CREATE DOMAIN account_flag AS boolean;
CREATE TYPE account_state AS ENUM ('open', 'closed');
CREATE DOMAIN retry_count AS integer CHECK (VALUE >= 0);
