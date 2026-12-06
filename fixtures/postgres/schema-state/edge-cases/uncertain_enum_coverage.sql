CREATE SCHEMA enum_review;
CREATE TYPE public.status AS ENUM ('open');
CREATE TYPE enum_review.status AS ENUM ('managed');
ALTER TYPE public.status RENAME VALUE 'missing' TO 'closed';
