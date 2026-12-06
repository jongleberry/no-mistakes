CREATE TABLE text_root (id int, msg text) PARTITION BY RANGE (id);
CREATE TABLE text_child PARTITION OF text_root DEFAULT;
CREATE INDEX substring_source ON text_root ((SUBSTRING(msg FROM 1 FOR 3)));
CREATE INDEX substring_call ON text_root (substring(msg, 1, 3));
CREATE INDEX substr_shorthand ON text_root (substr(msg, 1, 3));
CREATE INDEX default_trim ON text_root ((TRIM(msg)));
CREATE INDEX explicit_trim ON text_root ((TRIM(BOTH 'x' FROM msg)));
CREATE INDEX leading_trim ON text_root ((TRIM(LEADING 'x' FROM msg)));
CREATE INDEX trailing_trim ON text_root ((TRIM(TRAILING FROM msg)));
