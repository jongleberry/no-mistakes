CREATE TABLE audit.events (
    id uuid PRIMARY KEY,
    generated audit."_EventState",
    history audit.event_state[][],
    pending audit.pending_state ARRAY,
    note audit.note
);
