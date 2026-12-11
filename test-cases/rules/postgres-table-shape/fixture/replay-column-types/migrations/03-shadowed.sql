CREATE TYPE public._delivery_state AS ENUM ('new', 'sent');
SET search_path TO audit, public;

CREATE TABLE public.notifications (
    status account_state,
    sent_at timestamptz,
    failed_at timestamptz
);

CREATE TABLE public.delivery_attempts (
    status _delivery_state,
    sent_at timestamptz,
    failed_at timestamptz
);
