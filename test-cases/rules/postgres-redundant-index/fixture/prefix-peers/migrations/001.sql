CREATE TABLE prefix_only (email text, id text, username text);
CREATE INDEX prefix_only_a ON prefix_only (email text_pattern_ops);
CREATE INDEX prefix_only_b ON prefix_only (email text_pattern_ops, id);

CREATE TABLE alone (email text, id text, username text);
CREATE INDEX alone_a ON alone (email text_pattern_ops);
CREATE INDEX alone_b ON alone (username);

CREATE TABLE equal_match (email text, id text, username text);
CREATE INDEX equal_match_a ON equal_match (email text_pattern_ops);
CREATE INDEX equal_match_b ON equal_match (email text_pattern_ops);

CREATE TABLE equal_miss (email text, id text, username text);
CREATE INDEX equal_miss_a ON equal_miss (email);
CREATE INDEX equal_miss_b ON equal_miss (email text_pattern_ops);

CREATE TABLE wider_match (email text, id text, username text);
CREATE INDEX wider_match_a ON wider_match (email);
CREATE INDEX wider_match_b ON wider_match (email text_pattern_ops);
CREATE INDEX wider_match_c ON wider_match (email text_pattern_ops, id);

CREATE TABLE both_widths (email text, id text, username text);
CREATE INDEX both_widths_a ON both_widths (email);
CREATE INDEX both_widths_b ON both_widths (email text_pattern_ops);
CREATE INDEX both_widths_c ON both_widths (email text_pattern_ops, id);
CREATE INDEX both_widths_d ON both_widths (email, id);

CREATE TABLE wider_miss (email text, id text, username text);
CREATE INDEX wider_miss_a ON wider_miss (email);
CREATE INDEX wider_miss_b ON wider_miss (email text_pattern_ops);
CREATE INDEX wider_miss_c ON wider_miss (email, id);

CREATE TABLE reverse_scan (email text, id text, username text);
CREATE INDEX reverse_scan_a ON reverse_scan (email);
CREATE INDEX reverse_scan_b ON reverse_scan (email text_pattern_ops);
CREATE INDEX reverse_scan_c ON reverse_scan (email text_pattern_ops DESC, id);

CREATE TABLE direction (email text, id text, username text);
CREATE INDEX direction_a ON direction (email);
CREATE INDEX direction_b ON direction (email text_pattern_ops);
CREATE INDEX direction_c ON direction (email text_pattern_ops DESC NULLS LAST, id);

CREATE TABLE placement (email text, id text, username text);
CREATE INDEX placement_a ON placement (email);
CREATE INDEX placement_b ON placement (email text_pattern_ops);
CREATE INDEX placement_c ON placement (email text_pattern_ops NULLS FIRST, id);

CREATE TABLE later_collation (email text, id text, username text);
CREATE INDEX later_collation_a ON later_collation (email, username);
CREATE INDEX later_collation_b ON later_collation (email text_pattern_ops, username);
CREATE INDEX later_collation_c ON later_collation (email text_pattern_ops, username COLLATE "C", id);

CREATE TABLE equal_collation (email text, id text, username text);
CREATE INDEX equal_collation_a ON equal_collation (email text_pattern_ops, username);
CREATE INDEX equal_collation_b ON equal_collation (email text_pattern_ops, username COLLATE "C");

CREATE TABLE later_operator (email text, id text, username text);
CREATE INDEX later_operator_a ON later_operator (email, username);
CREATE INDEX later_operator_b ON later_operator (email text_pattern_ops, username);
CREATE INDEX later_operator_c ON later_operator (email text_pattern_ops, username text_pattern_ops, id);

CREATE TABLE equal_operator (email text, id text, username text);
CREATE INDEX equal_operator_a ON equal_operator (email text_pattern_ops, username);
CREATE INDEX equal_operator_b ON equal_operator (email text_pattern_ops, username text_pattern_ops);

CREATE TABLE later_direction (email text, id text, username text);
CREATE INDEX later_direction_a ON later_direction (email, username);
CREATE INDEX later_direction_b ON later_direction (email text_pattern_ops, username);
CREATE INDEX later_direction_c ON later_direction (email text_pattern_ops, username DESC NULLS LAST, id);

CREATE TABLE equal_direction (email text, id text, username text);
CREATE INDEX equal_direction_a ON equal_direction (email text_pattern_ops, username);
CREATE INDEX equal_direction_b ON equal_direction (email text_pattern_ops, username DESC NULLS LAST);

CREATE TABLE later_placement (email text, id text, username text);
CREATE INDEX later_placement_a ON later_placement (email, username);
CREATE INDEX later_placement_b ON later_placement (email text_pattern_ops, username);
CREATE INDEX later_placement_c ON later_placement (email text_pattern_ops, username NULLS FIRST, id);

CREATE TABLE equal_placement (email text, id text, username text);
CREATE INDEX equal_placement_a ON equal_placement (email text_pattern_ops, username);
CREATE INDEX equal_placement_b ON equal_placement (email text_pattern_ops, username NULLS FIRST);

CREATE TABLE later_ops_match (email text, id text, username text);
CREATE INDEX later_ops_match_a ON later_ops_match (email, username);
CREATE INDEX later_ops_match_b ON later_ops_match (email, username text_pattern_ops);
CREATE INDEX later_ops_match_c ON later_ops_match (email, username text_pattern_ops, id);

CREATE TABLE equal_all (email text, id text, username text);
CREATE INDEX equal_all_a ON equal_all (email COLLATE "C" DESC NULLS LAST, username text_pattern_ops);
CREATE INDEX equal_all_b ON equal_all (email COLLATE "C" DESC NULLS LAST, username text_pattern_ops);

CREATE TABLE later_match (email text, id text, username text);
CREATE INDEX later_match_a ON later_match (email, username);
CREATE INDEX later_match_b ON later_match (email text_pattern_ops, username COLLATE "C" DESC NULLS LAST);
CREATE INDEX later_match_c ON later_match (email text_pattern_ops, username COLLATE "C" DESC NULLS LAST, id);

CREATE TABLE leading_match (email text, id text, username text);
CREATE INDEX leading_match_a ON leading_match (email);
CREATE INDEX leading_match_b ON leading_match (email COLLATE "C");
CREATE INDEX leading_match_c ON leading_match (email COLLATE "C", id);

CREATE TABLE leading_miss (email text, id text, username text);
CREATE INDEX leading_miss_a ON leading_miss (email);
CREATE INDEX leading_miss_b ON leading_miss (email COLLATE "C");
CREATE INDEX leading_miss_c ON leading_miss (email, id);

CREATE TABLE unique_short (email text, id text, username text);
CREATE INDEX unique_short_a ON unique_short (email);
CREATE UNIQUE INDEX unique_short_b ON unique_short (email text_pattern_ops);
CREATE INDEX unique_short_c ON unique_short (email text_pattern_ops, id);

CREATE TABLE unique_cover (email text, id text, username text);
CREATE INDEX unique_cover_a ON unique_cover (email);
CREATE INDEX unique_cover_b ON unique_cover (email text_pattern_ops);
CREATE UNIQUE INDEX unique_cover_c ON unique_cover (email text_pattern_ops, id);

CREATE TABLE parent_attached_short (email text, id text, username text) PARTITION BY LIST (id);
CREATE TABLE attached_short PARTITION OF parent_attached_short DEFAULT;
CREATE INDEX attached_short_a ON attached_short (email);
CREATE INDEX attached_short_b ON attached_short (email text_pattern_ops);
CREATE INDEX attached_short_c ON attached_short (email, id);
CREATE INDEX parent_attached_short_idx ON parent_attached_short (email);

CREATE TABLE parent_attached_cover (email text, id text, username text) PARTITION BY LIST (id);
CREATE TABLE attached_cover PARTITION OF parent_attached_cover DEFAULT;
CREATE INDEX attached_cover_a ON attached_cover (email);
CREATE INDEX attached_cover_b ON attached_cover (email text_pattern_ops);
CREATE INDEX attached_cover_c ON attached_cover (email, id);
CREATE INDEX parent_attached_cover_idx ON parent_attached_cover (email, id);

CREATE TABLE same_filter (email text, id text, username text);
CREATE INDEX same_filter_a ON same_filter (email) WHERE id IS NOT NULL;
CREATE INDEX same_filter_b ON same_filter (email text_pattern_ops) WHERE id IS NOT NULL;
CREATE INDEX same_filter_c ON same_filter (email text_pattern_ops, id) WHERE id IS NOT NULL;

CREATE TABLE other_filter (email text, id text, username text);
CREATE INDEX other_filter_a ON other_filter (email) WHERE id IS NOT NULL;
CREATE INDEX other_filter_b ON other_filter (email text_pattern_ops) WHERE id IS NOT NULL;
CREATE INDEX other_filter_c ON other_filter (email text_pattern_ops, id) WHERE id IS NULL;

CREATE TABLE other_equal (email text, id text, username text);
CREATE INDEX other_equal_a ON other_equal (email) WHERE id IS NOT NULL;
CREATE INDEX other_equal_b ON other_equal (email text_pattern_ops) WHERE id IS NULL;

CREATE TABLE expression_pair (email text, id text, username text);
CREATE INDEX expression_pair_a ON expression_pair (LOWER(username));
CREATE INDEX expression_pair_b ON expression_pair (LOWER(username) text_pattern_ops);

CREATE SCHEMA east;
CREATE SCHEMA west;
CREATE FUNCTION east.eligible(text) RETURNS boolean LANGUAGE SQL IMMUTABLE AS 'SELECT $1 <> $1';
CREATE FUNCTION west.eligible(text) RETURNS boolean LANGUAGE SQL IMMUTABLE AS 'SELECT $1 = $1';
CREATE TABLE public.bindings (email text, id text);
SET search_path = east, public;
CREATE INDEX narrow_binding ON public.bindings (email) WHERE eligible(email);
SET search_path = west, public;
CREATE INDEX wide_binding ON public.bindings (email, id) WHERE eligible(email);
