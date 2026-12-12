INSERT INTO loom.batches_small (id, dye_id, details) VALUES (1, $1, jsonb_build_object('dyeId', $1));
INSERT INTO loom.batches_small (id, details) VALUES (2, jsonb_build_object('dyeId', $1));
