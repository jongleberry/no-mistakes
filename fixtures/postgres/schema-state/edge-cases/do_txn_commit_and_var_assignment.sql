CREATE TABLE public.orders (id int);
DO $$
BEGIN
    CREATE TABLE public.audit_log (id int);
    COMMIT;
    IF current_setting('app.reset', true) = 'yes' THEN
        ROLLBACK;
    END IF;
END
$$;

CREATE TABLE public.events_2026 (id int);
DO $$
DECLARE
    rollback boolean;
    commit boolean;
BEGIN
    DROP TABLE public.events_2026;
    IF current_setting('app.flag', true) = 'yes' THEN
        rollback := true;
        commit := false;
    END IF;
END
$$;
