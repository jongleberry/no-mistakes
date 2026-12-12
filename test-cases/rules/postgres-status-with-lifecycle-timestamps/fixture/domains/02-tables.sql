CREATE TABLE parcels (status text, sent_at public.event_time, failed_at public.clock_time);
CREATE TABLE letters (status text, sent_at timestamptz, failed_at timestamp);
CREATE TABLE batches (status text, sent_at public.time_list, failed_at timestamp);
CREATE TABLE labels (status text, sent_at public.label, failed_at timestamp);
CREATE TABLE dispatches (status text, sent_at public.dispatch_time, failed_at timestamp);
