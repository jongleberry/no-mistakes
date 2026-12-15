import { query } from "@example/db";

query(`SELECT (payload).* FROM public.envelopes`);
query(`SELECT (label).* FROM public.envelopes`);
