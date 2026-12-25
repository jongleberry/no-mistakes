-- Remove shipment_items entirely: the table is gone at the end.
CREATE TABLE shipment_items (
  shipment_id integer,
  item_id integer
);
ALTER TABLE shipment_items ADD CONSTRAINT shipment_items_pkey PRIMARY KEY (shipment_id, item_id);
CREATE INDEX shipment_items_shipment_id_idx ON shipment_items (shipment_id);
DROP TABLE shipment_items;
