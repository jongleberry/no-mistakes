CREATE DOMAIN public.clock_tick AS pg_catalog."timestamp";
CREATE DOMAIN public.states AS text[];
CREATE DOMAIN public.state_list AS public.states;
CREATE TABLE arrivals (status text, sent_at public.clock_tick, failed_at timestamp);
CREATE TABLE transitions (status public.state_list, sent_at timestamp, failed_at timestamp);
