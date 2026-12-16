MERGE INTO widgets w USING incoming i ON w.id = i.id
WHEN MATCHED THEN DELETE
RETURNING *, old.*, new.*, i.*;
INSERT INTO widgets VALUES (1) RETURNING new.*;
UPDATE widgets SET id = 1 RETURNING old.*;
DELETE FROM widgets RETURNING WITH (OLD AS prior) prior.*;
