import { query } from "@example/db";
query(
  "MERGE INTO iris_bins b USING iris_feed f ON b.id=f.id WHEN NOT MATCHED THEN INSERT DEFAULT VALUES",
);
query("MERGE INTO iris_bins USING iris_feed ON true WHEN NOT MATCHED THEN INSERT DEFAULT");
