UPDATE public.items SET g = 1;
UPDATE items SET g = 1;
UPDATE public.gone SET g = 1;
UPDATE gone SET g = 1;
UPDATE fresh SET g = 1;
SET search_path TO app, public;
UPDATE peer SET g = 1;
SET search_path TO public, app;
UPDATE peer SET g = 2;
