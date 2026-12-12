SELECT id FROM public.flight_cards WHERE kite_id = $1 OR glider_id = $1;
SELECT id FROM public.flight_cards WHERE kite_id = $1 OR spare_kite_id = $1;
