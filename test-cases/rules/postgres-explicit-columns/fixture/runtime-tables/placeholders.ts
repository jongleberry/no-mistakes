import { query } from "@example/db";

export function loadEvents() {
  return query("SELECT * FROM public.events_202601");
}

export function loadUnknownEvents(table: string) {
  return query(`SELECT * FROM ${table} WHERE event_id > 0`);
}

export function loadPlaceholderStatement() {
  // Exercise the statement path with the relation name published by recovery.
  return query("SELECT * FROM sql_placeholder_1 WHERE event_id > 0");
}

export function loadQualifiedPlaceholderStatement() {
  return query("SELECT * FROM public.sql_placeholder_1 WHERE event_id > 0");
}

export function loadPartialPlaceholderStatement() {
  return query("SELECT * FROM public.events_sql_placeholder_1 WHERE event_id > 0");
}
