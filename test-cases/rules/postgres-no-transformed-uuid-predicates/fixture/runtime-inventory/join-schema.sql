CREATE TABLE public.indexed_labels (label text);
CREATE INDEX indexed_labels_lower_idx ON public.indexed_labels (lower(label));
CREATE TABLE public.unindexed_labels (label text);
CREATE TABLE public.collated_labels (label text);
CREATE INDEX collated_labels_lower_idx ON public.collated_labels ((lower(label)) COLLATE "C");
CREATE TABLE public.pattern_labels (label text);
CREATE INDEX pattern_labels_lower_idx ON public.pattern_labels ((lower(label)) text_pattern_ops);
CREATE TABLE public.default_labels (label text);
CREATE INDEX default_labels_lower_idx ON public.default_labels ((lower(label)) pg_catalog.text_ops);
