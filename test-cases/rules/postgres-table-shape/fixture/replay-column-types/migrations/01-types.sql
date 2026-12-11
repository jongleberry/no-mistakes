CREATE TYPE public.account_state AS ENUM ('new', 'sent');
CREATE DOMAIN public.finite_state AS text;
