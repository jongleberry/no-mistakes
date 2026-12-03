CREATE TYPE public.regular_array_mood AS ENUM ('active');
CREATE TABLE public.regular_array_refs (label public.regular_array_mood[] PRIMARY KEY);
CREATE TABLE public.implicit_array_name (label public._regular_array_mood PRIMARY KEY);
CREATE TYPE public._collision_mood AS ENUM ('unrelated');
CREATE TYPE public.collision_mood AS ENUM ('active');
CREATE TABLE public.array_name_collision (label public._collision_mood_1 PRIMARY KEY);
CREATE TABLE public.unrelated_array_name_collision (label public._collision_mood PRIMARY KEY);
CREATE TABLE public.array_partition_scope (label public._collision_mood_1 NOT NULL)
PARTITION BY RANGE (label);
CREATE TABLE public.array_partition_leaf PARTITION OF public.array_partition_scope DEFAULT;
DROP TYPE public.regular_array_mood CASCADE;
DROP TYPE public.collision_mood CASCADE;
CREATE TYPE public."aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaé" AS ENUM ('active');
CREATE TABLE public.clipped_array_name (label public."_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" PRIMARY KEY);
DROP TYPE public."aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaé" CASCADE;
