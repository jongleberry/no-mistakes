WITH moved AS (MERGE INTO iris_bins b USING iris_feed f JOIN iris_prices p ON f.id=p.id ON b.id=f.id WHEN MATCHED THEN DELETE RETURNING b.id) SELECT * FROM moved;
