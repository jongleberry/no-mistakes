CREATE DOMAIN public.string AS text;
CREATE FUNCTION public.named_arg(string) RETURNS integer LANGUAGE SQL AS 'SELECT 1';
CREATE FUNCTION public.array_arg(string[]) RETURNS integer LANGUAGE SQL AS 'SELECT 2';
DROP FUNCTION public.array_arg(string[]);
CREATE FUNCTION public.qualified_arg(public.string) RETURNS integer LANGUAGE SQL AS 'SELECT 3';
DROP FUNCTION public.qualified_arg(public.string);
