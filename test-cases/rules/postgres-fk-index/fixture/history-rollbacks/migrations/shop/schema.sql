-- Another database with tables of the same names.
CREATE TABLE payments (id uuid PRIMARY KEY, total integer);
CREATE TABLE refunds (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
