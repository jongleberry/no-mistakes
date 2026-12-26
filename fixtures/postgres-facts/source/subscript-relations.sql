UPDATE bins SET quantities[1] = feed.n FROM feed WHERE bins.id = feed.id;
INSERT INTO bins (quantities[2]) VALUES (3);
UPDATE broken SET quantities[1] = ;
