CREATE TABLE bookmarks (
  article_id uuid
);

CREATE TABLE articles (
  id uuid
);

ALTER TABLE articles ADD UNIQUE (id);
ALTER TABLE bookmarks ADD CONSTRAINT fk FOREIGN KEY (article_id) REFERENCES articles (id);
