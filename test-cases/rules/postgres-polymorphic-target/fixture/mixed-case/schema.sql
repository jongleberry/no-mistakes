CREATE TABLE "Orders" (
  id uuid,
  ref_type text,
  ref_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE "Order Items" (
  id uuid,
  ref_type text,
  ref_id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE plain (
  id uuid,
  ref_type text,
  ref_id uuid,
  PRIMARY KEY (id)
);
