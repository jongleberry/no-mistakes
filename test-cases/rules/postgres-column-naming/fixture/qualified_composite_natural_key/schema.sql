CREATE TABLE users (
  id uuid,
  org_id uuid
);

CREATE TABLE line_grants (
  account_id uuid,
  user_id uuid
);

CREATE TABLE public.currencies (
  currency_code text
);

CREATE TABLE orders (
  currency_code text,
  external_id uuid
);

CREATE TABLE public.articles (
  id uuid
);

CREATE TABLE bookmarks (
  article_id uuid
);

CREATE TABLE payments (
  external_id uuid
);

ALTER TABLE users ADD UNIQUE (org_id, id);
ALTER TABLE public.currencies ADD UNIQUE (currency_code);
ALTER TABLE public.articles ADD UNIQUE (id);
ALTER TABLE orders ADD UNIQUE (external_id);
ALTER TABLE line_grants ADD CONSTRAINT grant_target FOREIGN KEY (account_id, user_id) REFERENCES users (org_id, id);
ALTER TABLE orders ADD CONSTRAINT currency FOREIGN KEY (currency_code) REFERENCES public.currencies (currency_code);
ALTER TABLE bookmarks ADD CONSTRAINT article FOREIGN KEY (article_id) REFERENCES public.articles (id);
ALTER TABLE payments ADD CONSTRAINT external FOREIGN KEY (external_id) REFERENCES orders (external_id);
