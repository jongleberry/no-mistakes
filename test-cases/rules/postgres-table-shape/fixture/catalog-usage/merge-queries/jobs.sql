MERGE INTO public.jobs AS j USING (VALUES (1)) AS s(id) ON j.id = s.id
WHEN MATCHED THEN UPDATE SET audit_note = 'created' RETURNING j.*;
