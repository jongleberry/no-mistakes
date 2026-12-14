import { query } from "@example/db";

query("INSERT INTO public.mix_05 VALUES (6, jsonb_build_object('pigmentId', 6))");
