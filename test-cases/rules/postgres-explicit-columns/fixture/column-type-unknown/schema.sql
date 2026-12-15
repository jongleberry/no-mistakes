CREATE VIEW widgets AS SELECT * FROM external_widgets;
CREATE TABLE envelopes (payload widgets);
