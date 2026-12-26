import { query } from "@example/db";
query(
  "MERGE INTO iris_bins b USING iris_feed f JOIN iris_prices p ON f.id=p.id ON b.id=f.id WHEN MATCHED THEN DELETE",
);
query("MERGE INTO iris_bins USING iris_feed JOIN ON");
