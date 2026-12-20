WITH page AS MATERIALIZED (
  SELECT source.tableoid, source.ctid FROM plain source
  WHERE source.id = $1::uuid LIMIT $2
), removed AS (
  DELETE FROM plain target USING page
  WHERE target.tableoid = page.tableoid AND target.ctid = page.ctid AND target.id = $1::uuid
)
SELECT EXISTS (SELECT 1 FROM page) AS selected;
WITH page AS MATERIALIZED (
  SELECT source.tableoid, source.ctid FROM partitioned source
  WHERE source.id = $1::uuid LIMIT $2
), removed AS (
  DELETE FROM partitioned target USING page
  WHERE target.tableoid = page.tableoid AND target.ctid = page.ctid AND target.id = $1::uuid
)
SELECT EXISTS (SELECT 1 FROM page) AS selected;
WITH page AS MATERIALIZED (
  SELECT source.tableoid, source.ctid FROM partitioned source
  WHERE source.id = $1::uuid LIMIT $2
), removed AS (
  DELETE FROM partitioned target USING page
  WHERE target.ctid = page.ctid AND target.id = $1::uuid
)
SELECT EXISTS (SELECT 1 FROM page) AS selected;
WITH page AS MATERIALIZED (
  SELECT source.tableoid, source.ctid FROM parent_rows source
  WHERE source.id = $1::uuid LIMIT $2
), removed AS (
  DELETE FROM parent_rows target USING page
  WHERE target.tableoid = page.tableoid AND target.ctid = page.ctid AND target.id = $1::uuid
)
SELECT EXISTS (SELECT 1 FROM page) AS selected;
