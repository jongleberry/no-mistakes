CREATE TYPE public.cascade_mood AS ENUM ('ok');
CREATE TABLE public.mood_parent (m public.cascade_mood, id integer) PARTITION BY LIST (m);
CREATE TABLE public.mood_leaf PARTITION OF public.mood_parent FOR VALUES IN ('ok');
CREATE TABLE public.other_moods (m public.cascade_mood, id integer);
DROP TYPE public.cascade_mood CASCADE;
