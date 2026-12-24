ALTER SEQUENCE invoice_number RESTART WITH 1000;
ALTER SEQUENCE IF EXISTS invoice_number INCREMENT BY 10;
ALTER SEQUENCE invoice_number AS bigint;
ALTER SEQUENCE invoice_number RENAME TO invoice_numbers;
