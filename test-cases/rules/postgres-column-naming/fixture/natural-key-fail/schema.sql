CREATE TABLE orders (
  currency text
);

CREATE TABLE bookmarks (
  item_id text
);

CREATE TABLE audits (
  xdelivery_key text
);

CREATE TABLE currencies (
  code text
);

CREATE TABLE articles (
  id text
);

CREATE TABLE delivery_records (
  delivery_key text
);

ALTER TABLE delivery_records ADD UNIQUE (delivery_key);
ALTER TABLE currencies ADD UNIQUE (code);
ALTER TABLE articles ADD UNIQUE (id);
ALTER TABLE orders ADD CONSTRAINT fk FOREIGN KEY (currency) REFERENCES currencies (code);
ALTER TABLE bookmarks ADD CONSTRAINT fk FOREIGN KEY (item_id) REFERENCES articles (id);
ALTER TABLE audits ADD CONSTRAINT fk FOREIGN KEY (xdelivery_key) REFERENCES delivery_records (delivery_key);
