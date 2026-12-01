CREATE TABLE events (owner text, active boolean, tier integer);
CREATE INDEX active_owner ON events (owner) WHERE active;
CREATE INDEX premium_owner ON events (owner) WHERE active AND tier = 2;
-- redundant-index-allow: The measured trial dashboard requires this smaller index.
CREATE INDEX trial_owner ON events (owner) WHERE active AND tier = 3;
-- redundant-index-allow:
CREATE INDEX legacy_owner ON events (owner) WHERE active AND tier = 4;
CREATE INDEX excluded_owner ON events (owner) WHERE active AND tier = 5;
CREATE INDEX pattern_owner ON events (owner text_pattern_ops) WHERE active AND tier = 6;
CREATE INDEX collated_owner ON events (owner COLLATE "C") WHERE active AND tier = 7;
CREATE INDEX inactive_owner ON events (owner) WHERE NOT active AND tier = 8;
CREATE INDEX retained_owner ON events (owner) WHERE active AND tier = 9; -- redundant-index-allow: The measured owner lookup needs this index.
CREATE INDEX unreviewed_owner ON events (owner) WHERE active AND tier = 10;
CREATE INDEX tier_active ON events (tier) INCLUDE (owner, active) WHERE active;
CREATE INDEX tier_premium ON events (tier) INCLUDE (active, owner) WHERE active AND tier = 2;
CREATE INDEX UPPER_REPORT_OWNER ON events (owner) WHERE active AND tier = 13; CREATE INDEX UPPER_REASON_OWNER ON events (owner) WHERE active AND tier = 14; -- redundant-index-allow: The second lookup needs a measured index.
CREATE INDEX events_reporting_active ON public.events_reporting (owner) WHERE active;
CREATE INDEX events_reporting_premium ON public.events_reporting (owner) WHERE active AND tier = 2;
CREATE INDEX "Foo_owner" ON events (owner) WHERE active AND tier = 31; -- redundant-index-allow: measured benefit for the premium owner report
CREATE INDEX foo_owner ON events (owner) WHERE active AND tier = 32;
CREATE INDEX "Daily.Owner" ON events (owner) WHERE active AND tier = 33;
CREATE INDEX unrelated_owner_idx ON other.events_reporting (owner) WHERE active AND tier = 40;
CREATE INDEX "MixedCaseOwner" ON events (owner);
CREATE INDEX wide_owner_idx ON events (owner, tier);
-- redundant-index-allow: The unnamed tier index is needed.
CREATE INDEX ON events (tier); CREATE INDEX unnamed_neighbor_owner ON events (owner) WHERE active AND tier = 44;
-- redundant-index-allow: The measured Unicode escape report needs this index.
CREATE INDEX uescape_owner ON events (owner) WHERE active AND tier = 50;
SELECT U&'\q' UESCAPE '!';
