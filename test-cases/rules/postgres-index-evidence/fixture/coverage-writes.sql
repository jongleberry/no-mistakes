UPDATE slots SET label = labels.label FROM labels WHERE slots.parent_id = $1 AND slots.label = labels.label;
