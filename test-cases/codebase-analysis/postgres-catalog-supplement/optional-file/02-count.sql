SELECT COUNT(active),
       COUNT(hidden),
       COUNT(active > 0) FROM public.signals;
