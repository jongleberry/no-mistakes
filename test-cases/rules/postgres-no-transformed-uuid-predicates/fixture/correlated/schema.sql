CREATE TABLE public.depots (id uuid PRIMARY KEY);
CREATE TABLE public.parcels (id uuid, depot uuid, PRIMARY KEY (depot, id));
CREATE TABLE public.parcels_203001 (id uuid, depot uuid);
