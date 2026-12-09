CREATE TABLE comments ( -- no-mistakes-disable-line postgres-polymorphic-target
  id uuid PRIMARY KEY,
  target_type text,
  target_id uuid
);

CREATE TABLE bookmarks (
  id uuid PRIMARY KEY,
  item_type text,
  item_id uuid
);
