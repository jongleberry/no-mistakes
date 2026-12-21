query("SELECT 1");
query(
  `WITH seed AS MATERIALIZED (SELECT 1) SELECT * FROM seed`
);
query("SELECT 2");
