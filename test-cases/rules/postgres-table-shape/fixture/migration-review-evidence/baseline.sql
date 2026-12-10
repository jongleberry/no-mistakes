CREATE SCHEMA shared;
CREATE TABLE shared.orders (id uuid PRIMARY KEY);
CREATE TYPE order_label AS ENUM ('ready', 'sent');
