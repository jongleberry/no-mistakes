VACUUM FULL FREEZE VERBOSE ANALYZE events;
VACUUM (VERBOSE 'TrUe', INDEX_CLEANUP $$auto$$) events;
VACUUM (VERBOSE "OFF", INDEX_CLEANUP E'on', ANALYZE U&'false') events;
VACUUM VERBOSE ANALYSE events;
VACUUM (VERBOSE, ANALYSE 'true') events;
CREATE TABLE derived_values (
  value integer,
  virtual_value integer GENERATED ALWAYS AS (value + 1) VIRTUAL,
  implicit_value integer GENERATED ALWAYS AS (value + 2),
  stored_value integer GENERATED ALWAYS AS (value + 3) STORED
);
VACUUM (BUFFER_USAGE_LIMIT "1GB") events;
VACUUM (VERBOSE) ONLY public.events, audit.events *;
VACUUM (ANALYZE) ONLY (public.events) (id);
VACUUM ("verbose", "analyze" true, "parallel" 0, "buffer_usage_limit" "1GB") events;
DO $$BEGIN END$$;
DO $$BEGIN BEGIN NULL; END; END$$;
DO $body$
<<outer_block>>
DECLARE counter integer;
BEGIN
    IF true THEN BEGIN NULL; END;
    END IF;
END outer_block
$body$;
VACUUM (BUFFER_USAGE_LIMIT U&'1GB' UESCAPE '!') events;
VACUUM (BUFFER_USAGE_LIMIT '1'
'GB') events;
DO $$BEGIN LOOP NULL; EXIT; END LOOP; END$$;
DO $$BEGIN CASE WHEN true THEN NULL; ELSE NULL; END CASE; END$$;
DO $$<<a_block>> BEGIN NULL; END A_BLOCK$$;
DO $$<<"A_Block">> BEGIN NULL; END "A_Block"$$;
DO $$<<a_block>> BEGIN NULL; END$$;
DO $$BEGIN <<a_loop>> LOOP EXIT; END LOOP a_loop; END$$;
VACUUM (VERBOSE 'tr' -- separator
'ue') events;
DO $$BEGIN DECLARE n int; BEGIN NULL; END; END$$;
DO $$BEGIN IF true THEN NULL; ELSIF false THEN NULL; END IF; END$$;
DO $$BEGIN NULL; EXCEPTION WHEN OTHERS THEN NULL; END$$;
VACUUM (BUFFER_USAGE_LIMIT 1024.0) events;
DO $$DECLARE a int; DECLARE b int; BEGIN NULL; END$$;
DO $$BEGIN ASSERT true; END$$;
