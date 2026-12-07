-- One read-only query for both coverages. Rust substitutes __SCHEMA__ (an SQL string literal),
-- __COVERAGE__ (a string literal) and __COMPLETE__ (true or false). Facts that only a complete
-- catalog carries sit behind CASE WHEN __COMPLETE__, so the two coverages cannot diverge: they
-- run the same relation selection and the same expressions for every shared field.
WITH RECURSIVE selected AS (
  SELECT oid FROM pg_namespace WHERE nspname = __SCHEMA__
), extension_members AS (
  SELECT classid, objid FROM pg_depend WHERE deptype = 'e'
), relations AS (
  -- The one relation-selection policy. Ordinary partition leaves with only cloned constraints
  -- roll up into their parent; retain leaves with their own primary or foreign key. Nested
  -- partitioned parents remain visible so relation-level checks can inspect their constraints.
  -- Sequences, TOAST, indexes, composite types and foreign tables (unsupported) are other relkinds.
  SELECT c.oid, c.relname, c.relkind, c.relispartition, c.relrowsecurity, c.relforcerowsecurity,
    CASE WHEN c.relispartition THEN (SELECT CASE
      WHEN parent.relnamespace = c.relnamespace THEN quote_ident(parent.relname)
      ELSE quote_ident(parent_ns.nspname) || '.' || quote_ident(parent.relname) END
      FROM pg_inherits i JOIN pg_class parent ON parent.oid = i.inhparent
      JOIN pg_namespace parent_ns ON parent_ns.oid = parent.relnamespace
      WHERE i.inhrelid = c.oid) END AS partition_of,
    ARRAY(SELECT CASE
      WHEN parent.relnamespace = c.relnamespace THEN quote_ident(parent.relname)
      ELSE quote_ident(parent_ns.nspname) || '.' || quote_ident(parent.relname) END AS name
      FROM pg_inherits i JOIN pg_class parent ON parent.oid = i.inhparent
      JOIN pg_namespace parent_ns ON parent_ns.oid = parent.relnamespace
      WHERE i.inhrelid = c.oid AND NOT c.relispartition ORDER BY name) AS inherited_from
  FROM pg_class c JOIN selected s ON s.oid = c.relnamespace
  WHERE c.relkind IN ('r', 'p', 'v', 'm') AND c.relpersistence <> 't'
    AND (NOT c.relispartition OR c.relkind = 'p' OR EXISTS (SELECT 1 FROM pg_constraint local_key
      WHERE local_key.conrelid = c.oid AND local_key.conparentid = 0
        AND local_key.contype IN ('p', 'f')))
    AND NOT EXISTS (SELECT 1 FROM extension_members e
                    WHERE e.classid = 'pg_class'::regclass AND e.objid = c.oid)
), omitted_partition_nodes AS (
  SELECT parent.oid AS parent_oid, child.oid, child.relkind
  FROM relations parent
  JOIN pg_inherits inheritance ON inheritance.inhparent = parent.oid
  JOIN pg_class child ON child.oid = inheritance.inhrelid
  WHERE parent.relkind = 'p' AND child.relispartition
    AND NOT EXISTS (SELECT 1 FROM relations retained WHERE retained.oid = child.oid)
  UNION ALL
  SELECT parent.parent_oid, child.oid, child.relkind
  FROM omitted_partition_nodes parent
  JOIN pg_inherits inheritance ON inheritance.inhparent = parent.oid
  JOIN pg_class child ON child.oid = inheritance.inhrelid
  WHERE parent.relkind = 'p' AND child.relispartition
    AND NOT EXISTS (SELECT 1 FROM relations retained WHERE retained.oid = child.oid)
), constraints AS (
  -- conparentid = 0 drops per-partition clones on ordinary leaves. Keep clones on nested
  -- partitioned parents so their own keys remain visible to catalog rules. contype 'n'
  -- (PostgreSQL 18 NOT NULL) is not a check.
  SELECT c.conrelid, quote_ident(c.conname) AS name, c.contype, c.convalidated AS validated,
    c.condeferrable AS deferrable,
    (SELECT jsonb_agg(a.attname ORDER BY k.ordinality)
     FROM unnest(c.conkey) WITH ORDINALITY k(attnum, ordinality)
     JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = k.attnum) AS columns,
    (SELECT jsonb_agg(quote_ident(a.attname) ORDER BY k.ordinality)
     FROM unnest(c.conkey) WITH ORDINALITY k(attnum, ordinality)
     JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = k.attnum) AS sql_columns,
    (SELECT jsonb_agg(a.attname ORDER BY k.ordinality)
     FROM unnest(c.confkey) WITH ORDINALITY k(attnum, ordinality)
     JOIN pg_attribute a ON a.attrelid = c.confrelid AND a.attnum = k.attnum) AS referenced_columns,
    (SELECT CASE WHEN f.relnamespace = (SELECT oid FROM selected) THEN quote_ident(f.relname)
            ELSE quote_ident(n.nspname) || '.' || quote_ident(f.relname) END
     FROM pg_class f JOIN pg_namespace n ON n.oid = f.relnamespace
     WHERE f.oid = c.confrelid) AS referenced_table,
    CASE c.confdeltype WHEN 'a' THEN 'NO ACTION' WHEN 'r' THEN 'RESTRICT' WHEN 'c' THEN 'CASCADE'
      WHEN 'n' THEN 'SET NULL' WHEN 'd' THEN 'SET DEFAULT' END AS on_delete,
    CASE c.confupdtype WHEN 'a' THEN 'NO ACTION' WHEN 'r' THEN 'RESTRICT' WHEN 'c' THEN 'CASCADE'
      WHEN 'n' THEN 'SET NULL' WHEN 'd' THEN 'SET DEFAULT' END AS on_update,
    pg_get_constraintdef(c.oid) AS definition
  FROM pg_constraint c JOIN relations r ON r.oid = c.conrelid
  WHERE (c.conparentid = 0 OR (r.relkind = 'p' AND r.relispartition))
    AND c.contype IN ('p', 'u', 'f', 'c')
), relation_indexes AS (
  SELECT r.oid, COALESCE((SELECT jsonb_object_agg(quote_ident(ic.relname), jsonb_build_object(
      'accessMethod', am.amname, 'unique', i.indisunique, 'primary', i.indisprimary,
      'constraintBacked', EXISTS (SELECT 1 FROM pg_constraint c WHERE c.conindid = i.indexrelid AND c.contype IN ('p', 'u', 'x')),
      'valid', i.indisvalid, 'ready', i.indisready, 'live', i.indislive, 'immediate', i.indimmediate,
      'predicate', pg_get_expr(i.indpred, i.indrelid), 'definition', pg_get_indexdef(i.indexrelid),
      -- INCLUDE columns follow the key columns in indkey and are never expressions.
      'includedColumns', COALESCE((SELECT jsonb_agg(ia.attname ORDER BY k.n)
        FROM generate_series(i.indnkeyatts + 1, i.indnatts) k(n)
        JOIN pg_attribute ia ON ia.attrelid = r.oid AND ia.attnum = i.indkey[k.n - 1]), '[]'::jsonb),
      'keys', (SELECT jsonb_agg(jsonb_build_object(
        'column', a.attname,
        'opclass', quote_ident(opns.nspname) || '.' || quote_ident(op.opcname),
        'collation', CASE WHEN co.oid IS NOT NULL THEN quote_ident(cons.nspname) || '.' || quote_ident(co.collname) END,
        'orderingSupported', COALESCE(op.opcdefault AND (CASE WHEN a.attnum IS NOT NULL THEN i.indcollation[k.n - 1] = a.attcollation ELSE i.indcollation[k.n - 1] = ixt.typcollation END), false),
        'expression', CASE WHEN a.attname IS NOT NULL THEN quote_ident(a.attname) ELSE pg_get_indexdef(i.indexrelid, k.n, true) END,
        'descending', (i.indoption[k.n - 1] & 1) <> 0,
        'nullsFirst', (i.indoption[k.n - 1] & 2) <> 0
      ) ORDER BY k.n) FROM generate_series(1, i.indnkeyatts) k(n)
        LEFT JOIN pg_attribute a ON a.attrelid = r.oid AND a.attnum = i.indkey[k.n - 1]
        JOIN pg_attribute ia ON ia.attrelid = i.indexrelid AND ia.attnum = k.n
        JOIN pg_type ixt ON ixt.oid = ia.atttypid
        JOIN pg_opclass op ON op.oid = i.indclass[k.n - 1]
        JOIN pg_namespace opns ON opns.oid = op.opcnamespace
        LEFT JOIN pg_collation co ON co.oid = i.indcollation[k.n - 1]
        LEFT JOIN pg_namespace cons ON cons.oid = co.collnamespace)
    ) || CASE WHEN r.partition_of IS NULL THEN '{}'::jsonb
         ELSE jsonb_build_object('attachedPartition', ic.relispartition) END)
      FROM pg_index i JOIN pg_class ic ON ic.oid = i.indexrelid JOIN pg_am am ON am.oid = ic.relam
       WHERE i.indrelid = r.oid), '{}'::jsonb) AS value
  FROM relations r
), tables AS (
  SELECT quote_ident(r.relname) AS name, jsonb_build_object(
    'relationKind', CASE r.relkind WHEN 'p' THEN 'partitioned table' ELSE 'table' END,
    'columns', COALESCE((SELECT jsonb_object_agg(a.attname, jsonb_build_object(
      'dataType', format_type(a.atttypid, a.atttypmod),
      'nullable', NOT a.attnotnull OR EXISTS (SELECT 1 FROM pg_constraint nn
        WHERE nn.conrelid = a.attrelid AND nn.contype = 'n'
          AND nn.conkey = ARRAY[a.attnum] AND NOT nn.convalidated),
      'ordinalPosition', a.position,
      'defaultExpression', CASE WHEN a.attgenerated = '' THEN pg_get_expr(d.adbin, d.adrelid) END,
      'generated', CASE a.attgenerated WHEN 's' THEN 'stored' WHEN 'v' THEN 'virtual' END,
      'generatedExpression', CASE WHEN a.attgenerated <> '' THEN pg_get_expr(d.adbin, d.adrelid) END,
      'identity', NULLIF(a.attidentity, ''),
      -- Only a collation other than the type's default; a type with no collation never has one.
      'collation', (SELECT quote_ident(cn.nspname) || '.' || quote_ident(co.collname)
        FROM pg_collation co JOIN pg_namespace cn ON cn.oid = co.collnamespace
        WHERE co.oid = a.attcollation
          AND a.attcollation <> (SELECT t.typcollation FROM pg_type t WHERE t.oid = a.atttypid))
    ) || CASE WHEN __COMPLETE__ THEN jsonb_build_object('comment', col_description(r.oid, a.attnum))
              ELSE '{}'::jsonb END)
      FROM (SELECT attrelid, attnum, attname, atttypid, atttypmod, attnotnull, attgenerated,
              attidentity, attcollation, row_number() OVER (ORDER BY attnum) AS position
            FROM pg_attribute WHERE attrelid = r.oid AND attnum > 0 AND NOT attisdropped) a
      LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum), '{}'::jsonb),
    'primaryKey', (SELECT jsonb_build_object('columns', c.columns, 'definition', c.definition)
                   FROM constraints c
                   WHERE c.conrelid = r.oid AND c.contype = 'p'),
    'uniqueConstraints', COALESCE((SELECT jsonb_object_agg(c.name,
      jsonb_build_object('columns', c.sql_columns)) FROM constraints c
      WHERE c.conrelid = r.oid AND c.contype = 'u'), '{}'::jsonb),
    'indexes', (SELECT value FROM relation_indexes WHERE oid = r.oid)
  ) || CASE WHEN __COMPLETE__ THEN jsonb_build_object(
    'comment', obj_description(r.oid, 'pg_class'),
    'rowSecurity', jsonb_build_object(
      'enabled', r.relrowsecurity, 'forced', r.relforcerowsecurity,
      'policies', COALESCE((SELECT jsonb_object_agg(quote_ident(p.polname), CASE p.polcmd
        WHEN 'r' THEN 'select' WHEN 'a' THEN 'insert' WHEN 'w' THEN 'update'
        WHEN 'd' THEN 'delete' ELSE 'all' END)
        FROM pg_policy p WHERE p.polrelid = r.oid), '{}'::jsonb)),
    'hasDescendants', EXISTS (SELECT 1 FROM pg_inherits i WHERE i.inhparent = r.oid),
    'physicalPartition', CASE WHEN r.relkind = 'p'
      THEN jsonb_build_object('key', pg_get_partkeydef(r.oid), 'defaultOnly',
        (SELECT p.partdefid <> 0 AND NOT EXISTS (
          SELECT 1 FROM pg_inherits i WHERE i.inhparent = p.partrelid AND i.inhrelid <> p.partdefid
        ) FROM pg_partitioned_table p WHERE p.partrelid = r.oid)) END,
    'foreignKeys', COALESCE((SELECT jsonb_object_agg(c.name, jsonb_build_object(
      'columns', c.columns, 'referencedTable', c.referenced_table,
      'referencedColumns', c.referenced_columns, 'onDelete', c.on_delete,
      'onUpdate', c.on_update, 'validated', c.validated, 'deferrable', c.deferrable,
       'definition', c.definition)) FROM constraints c
      WHERE c.conrelid = r.oid AND c.contype = 'f'), '{}'::jsonb),
    'checkConstraints', COALESCE((SELECT jsonb_object_agg(c.name, jsonb_build_object(
      'definition', c.definition, 'validated', c.validated)) FROM constraints c
      WHERE c.conrelid = r.oid AND c.contype = 'c'), '{}'::jsonb),
    -- tgenabled O and A fire in a normal session. A disabled (D) or replica-only (R) trigger
    -- does not, and pg_get_triggerdef does not say so, so it would read as active.
    'triggers', COALESCE((SELECT jsonb_object_agg(quote_ident(t.tgname),
      jsonb_build_object('definition', pg_get_triggerdef(t.oid))) FROM pg_trigger t
      WHERE t.tgrelid = r.oid AND NOT t.tgisinternal AND t.tgenabled IN ('O', 'A')), '{}'::jsonb)
  ) || CASE WHEN r.relkind = 'p' THEN jsonb_build_object(
    'omittedPartitionLeaves', (SELECT count(*) FROM omitted_partition_nodes leaf
      WHERE leaf.parent_oid = r.oid AND leaf.relkind = 'r')
  ) ELSE '{}'::jsonb END
    || CASE WHEN r.partition_of IS NULL THEN '{}'::jsonb
       ELSE jsonb_build_object('partitionOf', r.partition_of) END
    || CASE WHEN cardinality(r.inherited_from) = 0 THEN '{}'::jsonb
       ELSE jsonb_build_object('inheritedFrom', r.inherited_from) END
  ELSE '{}'::jsonb END AS value FROM relations r WHERE r.relkind IN ('r', 'p')
), functions AS (
  -- pg_get_functiondef fails on aggregates and does not describe window functions: prokind f/p only.
  SELECT quote_ident(p.proname) || '(' || pg_get_function_identity_arguments(p.oid) || ')' AS key,
    jsonb_build_object('definition', pg_get_functiondef(p.oid), 'returnsSet', p.proretset) AS value
  FROM pg_proc p JOIN selected s ON s.oid = p.pronamespace
  WHERE p.prokind IN ('f', 'p') AND NOT EXISTS (SELECT 1 FROM extension_members e
                                                WHERE e.classid = 'pg_proc'::regclass AND e.objid = p.oid)
), enums AS (
  -- Keyed by the type as a column renders it (format_type under the same search_path), so a
  -- column's element type always finds its enum, including an external enum directly used by
  -- a selected table's scalar or array column and one named like a pg_catalog type.
  -- Unreferenced external enums and enums reached only through domains stay out.
  -- A zero-label enum is legal, and jsonb_agg of no rows is NULL, so it is coalesced to [].
  SELECT format_type(t.oid, NULL) AS key, jsonb_build_object('values', COALESCE((SELECT
    jsonb_agg(v.enumlabel ORDER BY v.enumsortorder) FROM pg_enum v WHERE v.enumtypid = t.oid),
    '[]'::jsonb)) AS value
  FROM pg_type t
  WHERE t.typtype = 'e' AND (t.typnamespace = (SELECT oid FROM selected) OR EXISTS (
      SELECT 1 FROM pg_attribute a JOIN relations r ON r.oid = a.attrelid
      JOIN pg_type column_type ON column_type.oid = a.atttypid
      WHERE (a.atttypid = t.oid OR column_type.typelem = t.oid)
        AND a.attnum > 0 AND NOT a.attisdropped
        AND r.relkind IN ('r', 'p')))
    AND NOT EXISTS (SELECT 1 FROM extension_members e
                                        WHERE e.classid = 'pg_type'::regclass AND e.objid = t.oid)
), extensions AS (
  -- Database-wide, keyed by name: drift in an installed extension or its version shows here.
  -- Objects an extension owns stay excluded from every other section.
  SELECT quote_ident(e.extname) AS key,
    jsonb_build_object('schema', n.nspname, 'version', e.extversion) AS value
  FROM pg_extension e JOIN pg_namespace n ON n.oid = e.extnamespace
), views AS (
  SELECT quote_ident(r.relname) AS key, jsonb_build_object('materialized', r.relkind = 'm',
    'definition', pg_get_viewdef(r.oid, true), 'comment', obj_description(r.oid, 'pg_class'),
    'columns', COALESCE((SELECT jsonb_object_agg(a.attname, jsonb_build_object(
      'dataType', format_type(a.atttypid, a.atttypmod),
      'ordinalPosition', a.position))
      FROM (SELECT attname, atttypid, atttypmod, row_number() OVER (ORDER BY attnum) AS position
            FROM pg_attribute WHERE attrelid = r.oid AND attnum > 0 AND NOT attisdropped) a),
      '{}'::jsonb),
    'indexes', (SELECT value FROM relation_indexes WHERE oid = r.oid)) AS value
  FROM relations r WHERE r.relkind IN ('v', 'm')
)
SELECT jsonb_build_object('formatVersion', 2, 'coverage', __COVERAGE__, 'schema', __SCHEMA__,
  'currentDatabase', current_database(),
  'tables', COALESCE((SELECT jsonb_object_agg(name, value) FROM tables), '{}'::jsonb))
  || CASE WHEN __COMPLETE__ THEN jsonb_build_object(
    'functions', COALESCE((SELECT jsonb_object_agg(key, value) FROM functions), '{}'::jsonb),
    'enums', COALESCE((SELECT jsonb_object_agg(key, value) FROM enums), '{}'::jsonb),
    'extensions', COALESCE((SELECT jsonb_object_agg(key, value) FROM extensions), '{}'::jsonb),
    'views', COALESCE((SELECT jsonb_object_agg(key, value) FROM views), '{}'::jsonb)
  ) ELSE '{}'::jsonb END
  __SEARCH_PATH_EVIDENCE__
WHERE EXISTS (SELECT 1 FROM selected);
