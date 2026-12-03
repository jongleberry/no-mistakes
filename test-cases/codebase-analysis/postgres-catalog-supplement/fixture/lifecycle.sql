CREATE TABLE deliveries (status text, sent_at timestamptz, failed_at timestamptz);
ALTER TABLE deliveries ENABLE ROW LEVEL SECURITY;
