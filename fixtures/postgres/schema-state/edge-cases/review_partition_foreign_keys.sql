CREATE TABLE public.timing_targets (id integer PRIMARY KEY);
CREATE TABLE public.timing_parent (id integer, owner integer) PARTITION BY RANGE (id);
ALTER TABLE public.timing_parent ADD CONSTRAINT timing_fk
    FOREIGN KEY (owner) REFERENCES public.timing_targets(id) DEFERRABLE INITIALLY DEFERRED;
CREATE TABLE public.timing_leaf (
    id integer,
    owner integer,
    CONSTRAINT local_fk FOREIGN KEY (owner) REFERENCES public.timing_targets(id)
        DEFERRABLE INITIALLY IMMEDIATE
);
ALTER TABLE public.timing_parent ATTACH PARTITION public.timing_leaf FOR VALUES FROM (0) TO (10);
ALTER TABLE public.timing_parent DROP CONSTRAINT timing_fk;

CREATE TABLE public.unresolved_targets (id integer, owner integer) PARTITION BY RANGE (id);
CREATE TABLE public.unresolved_leaf PARTITION OF public.unresolved_targets FOR VALUES FROM (0) TO (10);
-- The baseline defines public.managed_owner.
ALTER TABLE public.unresolved_targets ADD CONSTRAINT baseline_fk
    FOREIGN KEY (owner) REFERENCES public.managed_owner;
