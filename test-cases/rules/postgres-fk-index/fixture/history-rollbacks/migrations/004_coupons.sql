-- migrate:up
CREATE TABLE coupons (id uuid PRIMARY KEY, user_id uuid REFERENCES users (id));
CREATE INDEX coupons_user_id_idx ON coupons (user_id);
