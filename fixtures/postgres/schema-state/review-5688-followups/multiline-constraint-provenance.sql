CREATE TABLE parents (
  id integer PRIMARY KEY
);

CREATE TABLE metrics (
  id integer
    PRIMARY KEY,
  parent_id integer
    REFERENCES parents (id),
  amount integer
    CHECK (
      amount > 0
    ),
  score integer
    CONSTRAINT score_nonneg
    CHECK (score >= 0),
  code varchar(32)
    UNIQUE,
  price numeric(10, 2)
    CONSTRAINT price_unique
    UNIQUE,
  CONSTRAINT metrics_balance_check
    CHECK (
      (amount + 1) >= score
    ),
  CHECK (
    amount < 1000
  )
);

CREATE TABLE orders (
  tenant_id integer NOT NULL,
  order_no integer NOT NULL,
  parent_id integer NOT NULL,
  PRIMARY KEY (
    tenant_id,
    order_no
  ),
  UNIQUE (
    parent_id,
    order_no
  ),
  FOREIGN KEY (parent_id)
    REFERENCES parents (id)
);

ALTER TABLE orders
  ADD CONSTRAINT orders_positive_no
  CHECK (
    order_no > 0
  );
