CREATE TYPE mood AS ENUM ('ok', 'sad');
CREATE TABLE orders (
  id bigint PRIMARY KEY,
  status mood,
  customer_mood mood
);
CREATE TABLE events (
  id bigint PRIMARY KEY,
  status mood
) PARTITION BY RANGE (id);
CREATE TABLE labels (
  id bigint PRIMARY KEY,
  title text
);
CREATE TABLE refunds (
  id bigint PRIMARY KEY,
  status mood
);
