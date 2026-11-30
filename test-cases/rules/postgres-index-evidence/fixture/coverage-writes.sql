UPDATE slots SET label = labels.label FROM labels WHERE slots.parent_id = $1 AND slots.label = labels.label;
UPDATE external_slots SET label = $1 WHERE parent_id = $2;
UPDATE wide_slots SET label = labels.label FROM labels WHERE wide_slots.parent_id = $1 AND wide_slots.label = labels.label;
UPDATE wide_slots SET label = labels.label FROM labels WHERE wide_slots.parent_id = $1 AND wide_slots.label = labels.label AND wide_slots.rank BETWEEN 0 AND 9223372036854775807;
DELETE FROM entries USING labels WHERE entries.parent_id = $1 AND entries.code = labels.code;
