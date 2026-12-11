CREATE TABLE public.accounts (
    id public.uuid PRIMARY KEY,
    account_ids public.uuid[],
    rank public."integer"
);
