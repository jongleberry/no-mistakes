MERGE INTO widgets w USING incoming i ON w.id = i.id
WHEN MATCHED THEN DELETE
RETURNING *, i.*, (w).*;
