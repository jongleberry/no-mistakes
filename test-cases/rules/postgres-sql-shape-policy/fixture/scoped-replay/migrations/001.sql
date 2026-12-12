CREATE TABLE public.paper_kites (id integer PRIMARY KEY);
CREATE TABLE public.gliders (id integer PRIMARY KEY);
CREATE TABLE public.flight_cards (
  id integer PRIMARY KEY,
  kite_id integer REFERENCES public.paper_kites(id),
  glider_id integer REFERENCES public.gliders(id),
  spare_kite_id integer REFERENCES public.paper_kites(id)
);
CREATE TABLE public.wind_notes (id integer PRIMARY KEY);

DO $$ BEGIN
  IF current_setting('migration.add_wind_note', true) = 'on' THEN
    ALTER TABLE public.wind_notes ADD COLUMN note text;
  END IF;
END $$;
