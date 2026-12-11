SET search_path TO audit, public;
CREATE TABLE public.account_keys (state account_state PRIMARY KEY);
CREATE TABLE public.array_keys (states account_state[] PRIMARY KEY);
CREATE TABLE public.unrelated (id uuid);
SET search_path TO "Audit", public;
CREATE TABLE public.mixed_case_keys (state account_state PRIMARY KEY);
