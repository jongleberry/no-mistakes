CREATE TABLE vines (tag uuid PRIMARY KEY, stock uuid);
CREATE TABLE grades (vine uuid UNIQUE);
CREATE VIEW trellis AS SELECT v.tag, v.stock FROM vines v LEFT JOIN grades z ON z.vine = v.tag;
