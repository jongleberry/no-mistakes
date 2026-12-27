-- +migrate Up
CREATE FUNCTION one() RETURNS integer AS $$
BEGIN
  RETURN 1;
END;
$$ LANGUAGE plpgsql;
-- +migrate Down
CREATE TABLE archived_customer_subscription_payment_notification_delivery_attempts (id bigint);
