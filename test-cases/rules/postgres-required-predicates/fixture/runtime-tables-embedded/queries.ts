import { query } from "@example/db";

export const declared = query("SELECT id FROM public.events_202601 WHERE tenant_id = 1");
export const missing = query("SELECT id FROM public.events_202601");
export const unknown = query("SELECT id FROM public.events_archive");
