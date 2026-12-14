INSERT INTO public.mix_01 VALUES (1, jsonb_build_object('pigmentId', 1));
INSERT INTO public.mix_02 AS m VALUES (2, '{"pigmentId":2}'::jsonb);
INSERT INTO public.mix_03 (pigment_id, details) VALUES (3, '{"pigmentId":3}'::jsonb);
INSERT INTO public.mix_04 VALUES (4, '{"pigmentId":4}'::jsonb);
INSERT INTO public.archive VALUES (5, '{"pigmentId":5}'::jsonb);
INSERT INTO "public"."mix_06" SELECT 7, '{"pigmentId":7}'::jsonb;
INSERT INTO public.mix_07 SELECT *, '{"pigmentId":8}'::jsonb FROM public.pigments;
INSERT INTO public.mix_08 VALUES (9, '{"pigmentId":9}'::jsonb);
