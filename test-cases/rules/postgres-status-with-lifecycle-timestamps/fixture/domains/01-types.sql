CREATE DOMAIN public.event_time AS timestamptz;
CREATE DOMAIN public.clock_time AS timestamp(3) without time zone;
CREATE DOMAIN public.time_list AS timestamptz[];
CREATE DOMAIN public.label AS text;
CREATE DOMAIN public.dispatch_time AS public.event_time;
