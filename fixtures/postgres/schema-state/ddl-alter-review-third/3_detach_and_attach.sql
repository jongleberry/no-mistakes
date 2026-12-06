ALTER TABLE identity_root DETACH PARTITION identity_middle;
ALTER TABLE identity_root ATTACH PARTITION identity_external DEFAULT;
