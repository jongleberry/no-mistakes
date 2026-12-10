-- no-mistakes-disable-next-line postgres-polymorphic-target
CREATE TABLE comments (
  id uuid PRIMARY KEY,
  target_type text,
  target_id uuid
);

CREATE TABLE bookmarks (
  id uuid PRIMARY KEY,
  item_type text,
  item_id uuid
);
