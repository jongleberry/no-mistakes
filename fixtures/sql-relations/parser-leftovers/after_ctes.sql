WITH s AS (SELECT 1), t AS (SELECT * FROM s) MERGE INTO iris_bins b USING iris_feed f JOIN iris_prices p ON f.id=p.id ON b.id=f.id WHEN MATCHED THEN DELETE;
