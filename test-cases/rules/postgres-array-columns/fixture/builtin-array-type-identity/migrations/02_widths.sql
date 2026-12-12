CREATE TABLE public.glyph_widths (
    unbounded_char pg_catalog._bpchar,
    unbounded_bit pg_catalog._bit,
    bounded_char pg_catalog._bpchar(5),
    bounded_bit pg_catalog._bit(5),
    span pg_catalog._interval(32767,3),
    day_second pg_catalog._interval(7176,5),
    day_only pg_catalog._interval(8),
    any_span pg_catalog._interval
);
