CREATE TABLE h264_videos (
  id bigint PRIMARY KEY,
  title text NOT NULL,
  note text,
  slug text GENERATED ALWAYS AS (lower(title)) STORED,
  CONSTRAINT h264_videos_slug_key UNIQUE (slug)
);
INSERT INTO h264_videos (id, title, note) VALUES (1, 'First', 'seed')
ON CONFLICT ON CONSTRAINT h264_videos_slug_key DO UPDATE SET note = EXCLUDED.note;
INSERT INTO h264_videos (id, title) VALUES (2, 'Second')
ON CONFLICT ON CONSTRAINT h264_videos_slug_key DO UPDATE SET title = EXCLUDED.title;
