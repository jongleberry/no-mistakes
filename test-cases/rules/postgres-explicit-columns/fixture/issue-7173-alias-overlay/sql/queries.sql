SELECT (payload).* FROM envelopes AS e(envelope_id);
SELECT (renamed_payload).* FROM envelopes AS e(envelope_id, renamed_payload);
SELECT (payload).* FROM envelopes AS e(envelope_id), uncatalogued AS u(x);
SELECT (payload).* FROM partial_envelopes AS e(envelope_id);
SELECT (payload).* FROM envelope_view AS e(envelope_id);
