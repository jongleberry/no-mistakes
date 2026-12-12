CREATE TYPE public.report_types AS ENUM ('a');

CREATE TABLE reports (
  kinds report_types[]
);
