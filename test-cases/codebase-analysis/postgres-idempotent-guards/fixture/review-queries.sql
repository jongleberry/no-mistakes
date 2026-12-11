SELECT DISTINCT id FROM public.readers WHERE id = $1;
SELECT id FROM public.parent WHERE id = $1;
SELECT id FROM ONLY public.parent WHERE id = $1;
SELECT id FROM public.renamed WHERE id = $1;
SELECT id FROM ONLY public.renamed WHERE id = $1;
SELECT id FROM public.books WHERE shelf_id = $1;
SELECT id FROM public.issues WHERE reader_id = $1;
SELECT id FROM public.readers;
