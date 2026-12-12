CREATE TABLE orders (
  currency_code text
);

CREATE TABLE currencies (
  code text
);

ALTER TABLE currencies ADD UNIQUE (code);
ALTER TABLE orders ADD CONSTRAINT fk FOREIGN KEY (currency_code) REFERENCES currencies (code);
