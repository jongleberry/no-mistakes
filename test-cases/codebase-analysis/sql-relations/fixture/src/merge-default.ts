import { sql } from "@example/db";

sql`WITH feed AS (SELECT * FROM iris_feed)
    MERGE INTO iris_bins USING feed ON true
    WHEN NOT MATCHED THEN INSERT DEFAULT VALUES`;

sql`WITH changed AS (
    MERGE INTO amber_bins USING amber_feed ON true
    WHEN NOT MATCHED THEN INSERT DEFAULT VALUES RETURNING id
) SELECT * FROM changed`;
