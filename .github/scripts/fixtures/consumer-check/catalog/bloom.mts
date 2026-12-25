query(
  `WITH seed AS MATERIALIZED (SELECT 1) SELECT * FROM seed`
);
