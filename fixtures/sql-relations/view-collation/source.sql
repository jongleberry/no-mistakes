CREATE VIEW iris_labels AS SELECT * FROM collation for ('x'::text) c;
SELECT * FROM iris_feed JOIN COLLATION /* context */ FOR (iris_feed.label) c ON true;
CREATE VIEW iris_from AS SELECT * FROM LATERAL COLLATION FOR ('x'::text) c;
CREATE VIEW iris_join AS SELECT c.* FROM iris_feed JOIN LATERAL COLLATION FOR (iris_feed.label) c ON true;
CREATE VIEW iris_comma AS SELECT c.* FROM iris_feed, LATERAL COLLATION FOR (iris_feed.label) c;
