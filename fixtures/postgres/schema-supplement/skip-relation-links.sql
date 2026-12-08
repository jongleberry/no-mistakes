CREATE TABLE parents (
    id bigint PRIMARY KEY
);
COMMENT ON TABLE parents IS 'migration comment';

CREATE TABLE part_parent (
    id bigint
) PARTITION BY RANGE (id);
COMMENT ON TABLE part_parent IS 'migration comment';

CREATE TABLE part_child PARTITION OF part_parent (
    CONSTRAINT part_child_pkey PRIMARY KEY (id)
) FOR VALUES FROM (1) TO (100);

CREATE TABLE kept_parent (
    id bigint PRIMARY KEY
);

CREATE TABLE inh_child (
    extra text
) INHERITS (parents, kept_parent);

CREATE TABLE col_target (
    id bigint PRIMARY KEY,
    code text UNIQUE
);

CREATE TABLE fk_child (
    id bigint PRIMARY KEY,
    parent_id bigint,
    target_code text,
    ok_id bigint,
    CONSTRAINT fk_parent FOREIGN KEY (parent_id) REFERENCES public.parents (id),
    CONSTRAINT fk_target_code FOREIGN KEY (target_code) REFERENCES public.col_target (code),
    CONSTRAINT fk_ok FOREIGN KEY (ok_id) REFERENCES public.col_target (id)
);

CREATE TABLE include_pk (
    id integer,
    payload text,
    CONSTRAINT include_pk_id_check CHECK (id > 0),
    CONSTRAINT include_pk_pkey PRIMARY KEY (id) INCLUDE (payload)
);
