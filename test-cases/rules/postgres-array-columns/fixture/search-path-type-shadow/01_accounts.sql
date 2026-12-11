CREATE TYPE public.account_state AS ENUM ('open', 'closed');
SET search_path TO audit, public;
CREATE TABLE public.accounts (
    states account_state[],
    qualified_states public.account_state[]
);
CREATE TABLE public.account_history (added integer, changed integer);
ALTER TABLE public.account_history ADD COLUMN states account_state[];
ALTER TABLE public.account_history ALTER COLUMN changed TYPE account_state[];
CREATE TYPE public.workflow_state AS ENUM ('queued', 'done');
CREATE TABLE public.workflows (states workflow_state[]);
