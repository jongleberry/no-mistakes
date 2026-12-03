CREATE TABLE identity_root (
    id bigint GENERATED ALWAYS AS IDENTITY,
    region int
) PARTITION BY RANGE (region);
CREATE TABLE identity_middle
    PARTITION OF identity_root DEFAULT PARTITION BY RANGE (region);
CREATE TABLE identity_leaf PARTITION OF identity_middle DEFAULT;

CREATE TABLE identity_external (
    id bigint NOT NULL,
    region int
) PARTITION BY RANGE (region);
CREATE TABLE identity_external_leaf PARTITION OF identity_external DEFAULT;
