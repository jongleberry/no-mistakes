DO $$
#variable_conflict use_variable
DECLARE t record;
BEGIN
  SELECT q.id INTO t FROM queue AS q ORDER BY q.id LIMIT 1;
  INSERT INTO public.t (id, a) VALUES (1, ARRAY[1, 0])
  ON CONFLICT (id) DO UPDATE SET a[EXCLUDED.id] = 2;
END
$$;
