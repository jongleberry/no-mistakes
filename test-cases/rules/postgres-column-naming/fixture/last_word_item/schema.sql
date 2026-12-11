CREATE TABLE bookmarks (
  item_id uuid
);

CREATE TABLE articles (
  id uuid
);

ALTER TABLE articles ADD UNIQUE (id);
ALTER TABLE bookmarks ADD CONSTRAINT fk FOREIGN KEY (item_id) REFERENCES articles (id);
