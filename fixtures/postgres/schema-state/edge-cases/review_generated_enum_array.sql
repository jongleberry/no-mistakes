CREATE TYPE public.view_mood AS ENUM ('ok');
CREATE VIEW public.explicit_array_type AS SELECT '{}'::public._view_mood AS moods;
CREATE VIEW public.ordinary_array_type AS SELECT '{}'::public.view_mood[] AS moods;
DROP TYPE public.view_mood CASCADE;
