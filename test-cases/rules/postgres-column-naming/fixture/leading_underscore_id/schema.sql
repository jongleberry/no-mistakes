CREATE TABLE odd (
  _id uuid
);

CREATE TABLE articles (
  id uuid
);

ALTER TABLE articles ADD UNIQUE (id);
ALTER TABLE odd ADD CONSTRAINT fk FOREIGN KEY (_id) REFERENCES articles (id);
