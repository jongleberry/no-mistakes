CREATE TABLE "Kept" (a int, b int);
CREATE TABLE Kept (a int, b int);
CREATE INDEX kept_quoted_a ON "Kept" (a);
CREATE INDEX kept_plain_a_b ON Kept (a, b);
