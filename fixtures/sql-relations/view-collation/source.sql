CREATE VIEW iris_labels AS SELECT * FROM collation for ('x'::text) c;
SELECT * FROM iris_feed JOIN COLLATION /* context */ FOR (iris_feed.label) c ON true;
