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
