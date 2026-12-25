CREATE INDEX removed_a ON public.removed (a);
CREATE INDEX removed_a_b ON public.removed (a, b);
CREATE INDEX folded_a ON Folded (a);
CREATE INDEX folded_a_b ON Folded (a, b);
CREATE INDEX kept_a ON "Kept" (a);
CREATE INDEX kept_a_b ON "Kept" (a, b);
CREATE TABLE rebuilt (a integer, b integer, UNIQUE (a, b));
