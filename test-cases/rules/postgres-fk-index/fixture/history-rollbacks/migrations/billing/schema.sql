CREATE TABLE payments (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
CREATE TABLE refunds (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
CREATE INDEX refunds_user_id_idx ON refunds (user_id);
