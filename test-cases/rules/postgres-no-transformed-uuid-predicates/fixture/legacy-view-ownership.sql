SELECT a.id FROM a CROSS JOIN constant_view WHERE id::text = 'abc';
SELECT a.id FROM a CROSS JOIN constant_view WHERE n::text = 'abc';
