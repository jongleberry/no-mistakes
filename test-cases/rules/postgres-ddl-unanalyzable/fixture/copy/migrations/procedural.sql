-- A COPY recovered from a DO body is not a top-level COPY data block.
DO $$BEGIN COPY accounts (id) FROM STDIN; END$$;
\.
