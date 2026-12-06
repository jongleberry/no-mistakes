CREATE TABLE external_child (id int, CONSTRAINT local_check CHECK (id > 0));
CREATE TABLE unrelated (id int);
