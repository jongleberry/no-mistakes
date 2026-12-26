CREATE VIEW iris_all AS SELECT (x,y) <> ALL (VALUES (1,2),(3,4)) FROM iris_feed;
CREATE VIEW iris_any AS SELECT (x,y) <= ANY (VALUES (1,2),(3,4)) FROM iris_feed;
