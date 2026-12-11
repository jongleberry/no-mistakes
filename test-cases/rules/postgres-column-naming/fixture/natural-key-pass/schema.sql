CREATE TABLE provider_follows (
  provider_user_id text
);

CREATE TABLE repair_markers (
  delivery_key text
);

CREATE TABLE recommendation_hosts (
  post_id text
);

CREATE TABLE audits (
  source_delivery_key text
);

CREATE TABLE post_recommendations (
  post_id text,
  PRIMARY KEY (post_id)
);

CREATE TABLE provider_accounts (
  provider_user_id text
);

CREATE TABLE delivery_records (
  delivery_key text
);

ALTER TABLE provider_accounts ADD UNIQUE (provider_user_id);
ALTER TABLE delivery_records ADD UNIQUE (delivery_key);
ALTER TABLE provider_follows ADD CONSTRAINT fk FOREIGN KEY (provider_user_id) REFERENCES provider_accounts (provider_user_id);
ALTER TABLE repair_markers ADD CONSTRAINT fk FOREIGN KEY (delivery_key) REFERENCES delivery_records (delivery_key);
ALTER TABLE recommendation_hosts ADD CONSTRAINT fk FOREIGN KEY (post_id) REFERENCES post_recommendations (post_id);
ALTER TABLE audits ADD CONSTRAINT fk FOREIGN KEY (source_delivery_key) REFERENCES delivery_records (delivery_key);
