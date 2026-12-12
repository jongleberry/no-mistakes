SELECT set_config('search_path', current_setting('fixture.schema'), false);
CREATE TABLE replay_target (id bigint);
SET search_path = public;
CREATE TABLE IF NOT EXISTS public.replay_target (id bigint, labels text[]);
