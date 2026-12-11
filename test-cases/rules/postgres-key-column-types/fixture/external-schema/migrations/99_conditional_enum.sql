CREATE TYPE public.state AS ENUM ('active');
DO $body$
BEGIN
    IF current_setting('app.enable_state', true) = 'on' THEN
        EXECUTE 'ALTER TYPE public.state ADD VALUE ''inactive''';
    END IF;
END
$body$;
