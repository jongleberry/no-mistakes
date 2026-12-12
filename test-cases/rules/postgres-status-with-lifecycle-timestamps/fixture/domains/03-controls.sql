CREATE TABLE pending (status text, sent_at public.event_time);
CREATE TABLE archived (status text, sent_at timestamptz, failed_at timestamp, retry_sent_at public.event_time);
CREATE TABLE lists (status text, sent_at public.event_time[], failed_at timestamp);
