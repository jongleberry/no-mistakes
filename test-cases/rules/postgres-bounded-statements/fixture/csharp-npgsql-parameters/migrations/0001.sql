CREATE TABLE orders (
  id bigint PRIMARY KEY,
  title text NOT NULL,
  tags text[] NOT NULL
);
