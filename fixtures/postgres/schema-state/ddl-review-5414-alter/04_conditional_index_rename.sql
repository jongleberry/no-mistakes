CREATE TABLE promotion (original int, replacement int);
CREATE UNIQUE INDEX candidate_index ON promotion (original);
CREATE UNIQUE INDEX replacement_index ON promotion (replacement);

DO $$
BEGIN
    IF current_setting('ddl_review.swap_index', true) = 'on' THEN
        EXECUTE 'ALTER INDEX candidate_index RENAME TO original_index';
        EXECUTE 'ALTER INDEX replacement_index RENAME TO candidate_index';
    END IF;
END;
$$;
