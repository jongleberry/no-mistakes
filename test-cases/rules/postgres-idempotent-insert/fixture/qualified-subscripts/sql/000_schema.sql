CREATE TYPE pos AS (id int);
CREATE TABLE t (id int PRIMARY KEY, k int[] UNIQUE, c pos UNIQUE, a int[]);
CREATE TABLE "T" ("Id" int PRIMARY KEY, a int[]);
CREATE TABLE queue (id int, k int[]);
