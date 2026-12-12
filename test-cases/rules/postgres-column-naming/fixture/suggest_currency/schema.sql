CREATE TABLE orders (
  currency text
);

CREATE TABLE currencies (
  code text
);

ALTER TABLE currencies ADD UNIQUE (code);
ALTER TABLE orders ADD CONSTRAINT fk FOREIGN KEY (currency) REFERENCES currencies (code);
