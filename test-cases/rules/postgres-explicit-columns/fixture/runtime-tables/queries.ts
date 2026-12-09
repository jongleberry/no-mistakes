import { query } from "@example/db";

export function loadEvents() {
  return query("SELECT * FROM public.events_202601");
}

export function loadOtherEvents() {
  return query("SELECT * FROM other.events_202601");
}

export function loadExistingTable() {
  return query("SELECT * FROM public.events_202501");
}

export function loadExistingView() {
  return query("SELECT * FROM public.events_202502");
}

export function loadInbox() {
  return query("SELECT * FROM public.inbox_202601");
}

export function loadEventVariant(includePayload: boolean) {
  return query(
    includePayload
      ? "SELECT * FROM public.events_202603"
      : "SELECT event_id FROM public.events_202603",
  );
}
