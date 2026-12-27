SELECT * FROM t WHERE id = %(id)s FOR UPDATE;
SELECT id FROM t WHERE id %% 2 = %(other)s FOR SHARE;
