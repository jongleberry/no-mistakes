ALTER FOREIGN TABLE public.reporting_source
    ALTER COLUMN amount OPTIONS (ADD column_name 'gross_amount');
