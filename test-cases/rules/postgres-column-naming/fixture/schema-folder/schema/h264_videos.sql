CREATE TABLE h264_videos (
  id bigint PRIMARY KEY,
  created_at timestamptz NOT NULL
);
CREATE FUNCTION is_recent(at timestamptz) RETURNS boolean LANGUAGE sql AS 'SELECT at > now() - make_interval(days => 1)';
