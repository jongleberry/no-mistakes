CREATE TABLE orders (
  order_currency text
);

CREATE TABLE currencies (
  code text
);

ALTER TABLE currencies ADD UNIQUE (code);
ALTER TABLE orders ADD CONSTRAINT fk FOREIGN KEY (order_currency) REFERENCES currencies (code);
