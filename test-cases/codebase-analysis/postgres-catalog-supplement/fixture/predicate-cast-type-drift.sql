CREATE TABLE measurements (
    id bigint NOT NULL,
    score double precision NOT NULL
);
CREATE INDEX explicit_cast_idx ON measurements (id) WHERE score > '0.1'::real;
CREATE INDEX untyped_literal_idx ON measurements (id) WHERE score > '0.2';
CREATE INDEX matching_casts_idx ON measurements (id) WHERE score > '0.3'::real AND score < '0.4';
