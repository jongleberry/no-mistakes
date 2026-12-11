CREATE TYPE public.account_state AS ENUM ('open', 'closed');
SET search_path TO audit, public;
CREATE TABLE audit.accounts (
    states account_state[],
    qualified_states public.account_state[]
);
