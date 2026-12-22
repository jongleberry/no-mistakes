-- One read-only query for both coverages. Rust substitutes __SCHEMA__ (an SQL string literal),
-- __COVERAGE__ (a string literal) and __COMPLETE__ (true or false). Facts that only a complete
-- catalog carries sit behind CASE WHEN __COMPLETE__, so the two coverages cannot diverge: they
-- run the same relation selection and the same expressions for every shared field.
-- The selected schema is visible for deparsing only. Qualify executable catalog references,
-- functions, types and operators so they bind in pg_catalog regardless of that schema.
WITH RECURSIVE selected AS (
  SELECT oid FROM pg_catalog.pg_namespace WHERE nspname OPERATOR(pg_catalog.=) __SCHEMA__
), extension_members AS (
  SELECT classid, objid FROM pg_catalog.pg_depend WHERE deptype OPERATOR(pg_catalog.=) 'e'
), relations AS (
  -- The one relation-selection policy. Ordinary partition leaves with only cloned constraints
  -- roll up into their parent; retain leaves with their own primary or foreign key. Nested
  -- partitioned parents remain visible so relation-level checks can inspect their constraints.
  -- Sequences, TOAST, indexes, composite types and foreign tables (unsupported) are other relkinds.
  SELECT c.oid, c.relname, c.relkind, c.relispartition, c.relrowsecurity, c.relforcerowsecurity,
    CASE WHEN c.relispartition THEN (SELECT CASE
      WHEN parent.relnamespace OPERATOR(pg_catalog.=) c.relnamespace THEN pg_catalog.quote_ident(parent.relname)
      ELSE pg_catalog.quote_ident(parent_ns.nspname) OPERATOR(pg_catalog.||) '.' OPERATOR(pg_catalog.||) pg_catalog.quote_ident(parent.relname) END
      FROM pg_catalog.pg_inherits i JOIN pg_catalog.pg_class parent ON parent.oid OPERATOR(pg_catalog.=) i.inhparent
      JOIN pg_catalog.pg_namespace parent_ns ON parent_ns.oid OPERATOR(pg_catalog.=) parent.relnamespace
      WHERE i.inhrelid OPERATOR(pg_catalog.=) c.oid) END AS partition_of,
    ARRAY(SELECT CASE
      WHEN parent.relnamespace OPERATOR(pg_catalog.=) c.relnamespace THEN pg_catalog.quote_ident(parent.relname)
      ELSE pg_catalog.quote_ident(parent_ns.nspname) OPERATOR(pg_catalog.||) '.' OPERATOR(pg_catalog.||) pg_catalog.quote_ident(parent.relname) END AS name
      FROM pg_catalog.pg_inherits i JOIN pg_catalog.pg_class parent ON parent.oid OPERATOR(pg_catalog.=) i.inhparent
      JOIN pg_catalog.pg_namespace parent_ns ON parent_ns.oid OPERATOR(pg_catalog.=) parent.relnamespace
      WHERE i.inhrelid OPERATOR(pg_catalog.=) c.oid AND NOT c.relispartition ORDER BY name) AS inherited_from
  FROM pg_catalog.pg_class c JOIN selected s ON s.oid OPERATOR(pg_catalog.=) c.relnamespace
  WHERE c.relkind OPERATOR(pg_catalog.=) ANY (ARRAY['r', 'p', 'v', 'm']::pg_catalog."char"[]) AND c.relpersistence OPERATOR(pg_catalog.<>) 't'
    AND (NOT c.relispartition OR c.relkind OPERATOR(pg_catalog.=) 'p' OR EXISTS (SELECT 1 FROM pg_catalog.pg_constraint local_key
      WHERE local_key.conrelid OPERATOR(pg_catalog.=) c.oid AND local_key.conparentid OPERATOR(pg_catalog.=) 0
        AND local_key.contype OPERATOR(pg_catalog.=) ANY (ARRAY['p', 'f']::pg_catalog."char"[])))
    AND NOT EXISTS (SELECT 1 FROM extension_members e
                    WHERE e.classid OPERATOR(pg_catalog.=) 'pg_catalog.pg_class'::pg_catalog.regclass AND e.objid OPERATOR(pg_catalog.=) c.oid)
), omitted_partition_nodes AS (
  SELECT parent.oid AS parent_oid, child.oid, child.relkind
  FROM relations parent
  JOIN pg_catalog.pg_inherits inheritance ON inheritance.inhparent OPERATOR(pg_catalog.=) parent.oid
  JOIN pg_catalog.pg_class child ON child.oid OPERATOR(pg_catalog.=) inheritance.inhrelid
  WHERE parent.relkind OPERATOR(pg_catalog.=) 'p' AND child.relispartition
    AND NOT EXISTS (SELECT 1 FROM relations retained WHERE retained.oid OPERATOR(pg_catalog.=) child.oid)
  UNION ALL
  SELECT parent.parent_oid, child.oid, child.relkind
  FROM omitted_partition_nodes parent
  JOIN pg_catalog.pg_inherits inheritance ON inheritance.inhparent OPERATOR(pg_catalog.=) parent.oid
  JOIN pg_catalog.pg_class child ON child.oid OPERATOR(pg_catalog.=) inheritance.inhrelid
  WHERE parent.relkind OPERATOR(pg_catalog.=) 'p' AND child.relispartition
    AND NOT EXISTS (SELECT 1 FROM relations retained WHERE retained.oid OPERATOR(pg_catalog.=) child.oid)
), constraints AS (
  -- conparentid = 0 drops per-partition clones on ordinary leaves. Keep clones on nested
  -- partitioned parents so their own keys remain visible to catalog rules. contype 'n'
  -- (PostgreSQL 18 NOT NULL) is not a check.
  SELECT c.conrelid, pg_catalog.quote_ident(c.conname) AS name, c.contype, c.convalidated AS validated,
    c.condeferrable AS deferrable,
    (SELECT pg_catalog.jsonb_agg(a.attname ORDER BY k.ordinality)
     FROM pg_catalog.unnest(c.conkey) WITH ORDINALITY k(attnum, ordinality)
     JOIN pg_catalog.pg_attribute a ON a.attrelid OPERATOR(pg_catalog.=) c.conrelid AND a.attnum OPERATOR(pg_catalog.=) k.attnum) AS columns,
    (SELECT pg_catalog.jsonb_agg(pg_catalog.quote_ident(a.attname) ORDER BY k.ordinality)
     FROM pg_catalog.unnest(c.conkey) WITH ORDINALITY k(attnum, ordinality)
     JOIN pg_catalog.pg_attribute a ON a.attrelid OPERATOR(pg_catalog.=) c.conrelid AND a.attnum OPERATOR(pg_catalog.=) k.attnum) AS sql_columns,
    (SELECT pg_catalog.jsonb_agg(a.attname ORDER BY k.ordinality)
     FROM pg_catalog.unnest(c.confkey) WITH ORDINALITY k(attnum, ordinality)
     JOIN pg_catalog.pg_attribute a ON a.attrelid OPERATOR(pg_catalog.=) c.confrelid AND a.attnum OPERATOR(pg_catalog.=) k.attnum) AS referenced_columns,
    (SELECT CASE WHEN f.relnamespace OPERATOR(pg_catalog.=) (SELECT oid FROM selected) THEN pg_catalog.quote_ident(f.relname)
            ELSE pg_catalog.quote_ident(n.nspname) OPERATOR(pg_catalog.||) '.' OPERATOR(pg_catalog.||) pg_catalog.quote_ident(f.relname) END
     FROM pg_catalog.pg_class f JOIN pg_catalog.pg_namespace n ON n.oid OPERATOR(pg_catalog.=) f.relnamespace
     WHERE f.oid OPERATOR(pg_catalog.=) c.confrelid) AS referenced_table,
    CASE
      WHEN c.confdeltype OPERATOR(pg_catalog.=) 'a' THEN 'NO ACTION'
      WHEN c.confdeltype OPERATOR(pg_catalog.=) 'r' THEN 'RESTRICT'
      WHEN c.confdeltype OPERATOR(pg_catalog.=) 'c' THEN 'CASCADE'
      WHEN c.confdeltype OPERATOR(pg_catalog.=) 'n' THEN 'SET NULL'
      WHEN c.confdeltype OPERATOR(pg_catalog.=) 'd' THEN 'SET DEFAULT'
    END AS on_delete,
    CASE
      WHEN c.confupdtype OPERATOR(pg_catalog.=) 'a' THEN 'NO ACTION'
      WHEN c.confupdtype OPERATOR(pg_catalog.=) 'r' THEN 'RESTRICT'
      WHEN c.confupdtype OPERATOR(pg_catalog.=) 'c' THEN 'CASCADE'
      WHEN c.confupdtype OPERATOR(pg_catalog.=) 'n' THEN 'SET NULL'
      WHEN c.confupdtype OPERATOR(pg_catalog.=) 'd' THEN 'SET DEFAULT'
    END AS on_update,
    pg_catalog.pg_get_constraintdef(c.oid) AS definition
  FROM pg_catalog.pg_constraint c JOIN relations r ON r.oid OPERATOR(pg_catalog.=) c.conrelid
  WHERE (c.conparentid OPERATOR(pg_catalog.=) 0 OR (r.relkind OPERATOR(pg_catalog.=) 'p' AND r.relispartition))
    -- A referenced partition gets a bookkeeping constraint on the same
    -- referencing relation. Only cross-relation clones represent inherited keys.
    AND NOT EXISTS (
      SELECT 1 FROM pg_catalog.pg_constraint parent_constraint
      WHERE c.contype OPERATOR(pg_catalog.=) 'f'
        AND parent_constraint.oid OPERATOR(pg_catalog.=) c.conparentid
        AND parent_constraint.conrelid OPERATOR(pg_catalog.=) c.conrelid
    )
    AND c.contype OPERATOR(pg_catalog.=) ANY (ARRAY['p', 'u', 'f', 'c']::pg_catalog."char"[])
), relation_indexes AS (
  SELECT r.oid, COALESCE((SELECT pg_catalog.jsonb_object_agg(pg_catalog.quote_ident(ic.relname), pg_catalog.jsonb_build_object(
      'accessMethod', am.amname, 'unique', i.indisunique, 'primary', i.indisprimary,
      'constraintBacked', EXISTS (SELECT 1 FROM pg_catalog.pg_constraint c WHERE c.conindid OPERATOR(pg_catalog.=) i.indexrelid AND c.contype OPERATOR(pg_catalog.=) ANY (ARRAY['p', 'u', 'x']::pg_catalog."char"[])),
      'valid', i.indisvalid, 'ready', i.indisready, 'live', i.indislive, 'immediate', i.indimmediate,
      'predicate', pg_catalog.pg_get_expr(i.indpred, i.indrelid), 'definition', pg_catalog.pg_get_indexdef(i.indexrelid),
      -- INCLUDE columns follow the key columns in indkey and are never expressions.
      'includedColumns', COALESCE((SELECT pg_catalog.jsonb_agg(ia.attname ORDER BY k.n)
        FROM pg_catalog.generate_series(i.indnkeyatts OPERATOR(pg_catalog.+) 1, i.indnatts) k(n)
        JOIN pg_catalog.pg_attribute ia ON ia.attrelid OPERATOR(pg_catalog.=) r.oid AND ia.attnum OPERATOR(pg_catalog.=) i.indkey[k.n OPERATOR(pg_catalog.-) 1]), '[]'::pg_catalog.jsonb),
      'keys', (SELECT pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
        'column', a.attname,
        'opclass', pg_catalog.quote_ident(opns.nspname) OPERATOR(pg_catalog.||) '.' OPERATOR(pg_catalog.||) pg_catalog.quote_ident(op.opcname),
        'collation', CASE WHEN co.oid IS NOT NULL THEN pg_catalog.quote_ident(cons.nspname) OPERATOR(pg_catalog.||) '.' OPERATOR(pg_catalog.||) pg_catalog.quote_ident(co.collname) END,
        'orderingSupported', COALESCE(am.amname OPERATOR(pg_catalog.=) 'btree' AND op.opcdefault AND (CASE
          WHEN a.attnum IS NOT NULL
            THEN i.indcollation[k.n OPERATOR(pg_catalog.-) 1] OPERATOR(pg_catalog.=) a.attcollation
          ELSE i.indcollation[k.n OPERATOR(pg_catalog.-) 1] OPERATOR(pg_catalog.=) ixt.typcollation
        END), false),
        'expression', CASE WHEN a.attname IS NOT NULL THEN pg_catalog.quote_ident(a.attname) ELSE pg_catalog.pg_get_indexdef(i.indexrelid, k.n, true) END,
        'descending', (i.indoption[k.n OPERATOR(pg_catalog.-) 1] OPERATOR(pg_catalog.&) 1) OPERATOR(pg_catalog.<>) 0,
        'nullsFirst', (i.indoption[k.n OPERATOR(pg_catalog.-) 1] OPERATOR(pg_catalog.&) 2) OPERATOR(pg_catalog.<>) 0
      ) ORDER BY k.n) FROM pg_catalog.generate_series(1, i.indnkeyatts) k(n)
        LEFT JOIN pg_catalog.pg_attribute a ON a.attrelid OPERATOR(pg_catalog.=) r.oid AND a.attnum OPERATOR(pg_catalog.=) i.indkey[k.n OPERATOR(pg_catalog.-) 1]
        JOIN pg_catalog.pg_attribute ia ON ia.attrelid OPERATOR(pg_catalog.=) i.indexrelid AND ia.attnum OPERATOR(pg_catalog.=) k.n
        JOIN pg_catalog.pg_type ixt ON ixt.oid OPERATOR(pg_catalog.=) ia.atttypid
        JOIN pg_catalog.pg_opclass op ON op.oid OPERATOR(pg_catalog.=) i.indclass[k.n OPERATOR(pg_catalog.-) 1]
        JOIN pg_catalog.pg_namespace opns ON opns.oid OPERATOR(pg_catalog.=) op.opcnamespace
        LEFT JOIN pg_catalog.pg_collation co ON co.oid OPERATOR(pg_catalog.=) i.indcollation[k.n OPERATOR(pg_catalog.-) 1]
        LEFT JOIN pg_catalog.pg_namespace cons ON cons.oid OPERATOR(pg_catalog.=) co.collnamespace)
    ) OPERATOR(pg_catalog.||) CASE WHEN r.partition_of IS NULL THEN '{}'::pg_catalog.jsonb
         ELSE pg_catalog.jsonb_build_object('attachedPartition', ic.relispartition) END)
      FROM pg_catalog.pg_index i JOIN pg_catalog.pg_class ic ON ic.oid OPERATOR(pg_catalog.=) i.indexrelid JOIN pg_catalog.pg_am am ON am.oid OPERATOR(pg_catalog.=) ic.relam
       WHERE i.indrelid OPERATOR(pg_catalog.=) r.oid), '{}'::pg_catalog.jsonb) AS value
  FROM relations r
), varchar_comparison AS (
  -- An exact visible pair wins over mixed candidates after its creation.
  SELECT pg_catalog.count(*) OPERATOR(pg_catalog.>) 0 AS present,
    COALESCE(pg_catalog.jsonb_object_agg(o.oprname, n.nspname), '{}'::pg_catalog.jsonb) AS operators
    FROM pg_catalog.pg_operator o
    JOIN pg_catalog.pg_namespace n ON n.oid OPERATOR(pg_catalog.=) o.oprnamespace
    WHERE o.oprleft OPERATOR(pg_catalog.=) 'pg_catalog.varchar'::pg_catalog.regtype
      AND o.oprright OPERATOR(pg_catalog.=) 'pg_catalog.varchar'::pg_catalog.regtype
      AND o.oprname OPERATOR(pg_catalog.=) ANY (ARRAY['=', '<>', '<', '>', '<=', '>=']::pg_catalog.name[])
      AND pg_catalog.pg_operator_is_visible(o.oid)
), varchar_overloads AS (
  -- User-defined binary alternatives to the exact comparison, by catalog identity.
  SELECT candidate.oprname AS symbol, owner_ns.nspname AS owner,
    left_ns.nspname AS left_schema, left_type.typname AS left_name,
    right_ns.nspname AS right_schema, right_type.typname AS right_name
  FROM pg_catalog.pg_operator candidate
  JOIN pg_catalog.pg_namespace owner_ns ON owner_ns.oid OPERATOR(pg_catalog.=) candidate.oprnamespace
  JOIN pg_catalog.pg_type left_type ON left_type.oid OPERATOR(pg_catalog.=) candidate.oprleft
  JOIN pg_catalog.pg_namespace left_ns ON left_ns.oid OPERATOR(pg_catalog.=) left_type.typnamespace
  JOIN pg_catalog.pg_type right_type ON right_type.oid OPERATOR(pg_catalog.=) candidate.oprright
  JOIN pg_catalog.pg_namespace right_ns ON right_ns.oid OPERATOR(pg_catalog.=) right_type.typnamespace
  WHERE (owner_ns.nspname OPERATOR(pg_catalog.<>) 'pg_catalog' OR candidate.oid OPERATOR(pg_catalog.>=) 16384::pg_catalog.oid)
    AND candidate.oprkind OPERATOR(pg_catalog.=) 'b'
    AND (SELECT operators FROM varchar_comparison) OPERATOR(pg_catalog.?) candidate.oprname::pg_catalog.text
    AND (candidate.oprleft OPERATOR(pg_catalog.<>) 'pg_catalog.varchar'::pg_catalog.regtype
      OR candidate.oprright OPERATOR(pg_catalog.<>) 'pg_catalog.varchar'::pg_catalog.regtype)
    AND pg_catalog.pg_operator_is_visible(candidate.oid)
), varchar_overload_inventory AS (
  SELECT ARRAY(SELECT DISTINCT symbol FROM varchar_overloads ORDER BY symbol) AS symbols,
    COALESCE(pg_catalog.jsonb_agg(pg_catalog.jsonb_build_object(
      'symbol', symbol, 'owner', owner,
      'left', pg_catalog.jsonb_build_object('schema', left_schema, 'name', left_name),
      'right', pg_catalog.jsonb_build_object('schema', right_schema, 'name', right_name)
    ) ORDER BY symbol, owner, left_schema, left_name, right_schema, right_name), '[]'::pg_catalog.jsonb) AS signatures
  FROM varchar_overloads
), tables AS (
  SELECT pg_catalog.quote_ident(r.relname) AS name, pg_catalog.jsonb_build_object(
    'relationKind', CASE WHEN r.relkind OPERATOR(pg_catalog.=) 'p' THEN 'partitioned table' ELSE 'table' END,
    'implicitVarcharToIntegerCast', EXISTS (
      SELECT 1 FROM pg_catalog.pg_cast
      WHERE castsource OPERATOR(pg_catalog.=) 'pg_catalog.varchar'::pg_catalog.regtype
        AND casttarget OPERATOR(pg_catalog.=) 'pg_catalog.int4'::pg_catalog.regtype
        AND castcontext OPERATOR(pg_catalog.=) 'i'
    ),
    'varcharComparisonCompetitors', (SELECT symbols FROM varchar_overload_inventory),
    'varcharComparisonOverloads', (SELECT signatures FROM varchar_overload_inventory),
    'varcharOperators', (SELECT operators FROM varchar_comparison),
    'visibleVarcharComparison', (SELECT present FROM varchar_comparison),
    'columns', COALESCE((SELECT pg_catalog.jsonb_object_agg(a.attname, pg_catalog.jsonb_build_object(
      'dataType', pg_catalog.format_type(a.atttypid, a.atttypmod),
      'nullable', NOT a.attnotnull OR EXISTS (SELECT 1 FROM pg_catalog.pg_constraint nn
        WHERE nn.conrelid OPERATOR(pg_catalog.=) a.attrelid AND nn.contype OPERATOR(pg_catalog.=) 'n'
          AND nn.conkey OPERATOR(pg_catalog.=) ARRAY[a.attnum] AND NOT nn.convalidated),
      'ordinalPosition', a.position,
      'defaultExpression', CASE WHEN a.attgenerated OPERATOR(pg_catalog.=) '' THEN pg_catalog.pg_get_expr(d.adbin, d.adrelid) END,
      'generated', CASE WHEN a.attgenerated OPERATOR(pg_catalog.=) 's' THEN 'stored' WHEN a.attgenerated OPERATOR(pg_catalog.=) 'v' THEN 'virtual' END,
      'generatedExpression', CASE WHEN a.attgenerated OPERATOR(pg_catalog.<>) '' THEN pg_catalog.pg_get_expr(d.adbin, d.adrelid) END,
      'identity', CASE WHEN a.attidentity OPERATOR(pg_catalog.=) '' THEN NULL ELSE a.attidentity END,
      -- Only a collation other than the type's default; a type with no collation never has one.
      'collation', (SELECT pg_catalog.quote_ident(cn.nspname) OPERATOR(pg_catalog.||) '.' OPERATOR(pg_catalog.||) pg_catalog.quote_ident(co.collname)
        FROM pg_catalog.pg_collation co JOIN pg_catalog.pg_namespace cn ON cn.oid OPERATOR(pg_catalog.=) co.collnamespace
        WHERE co.oid OPERATOR(pg_catalog.=) a.attcollation
          AND a.attcollation OPERATOR(pg_catalog.<>) (SELECT t.typcollation FROM pg_catalog.pg_type t WHERE t.oid OPERATOR(pg_catalog.=) a.atttypid))
    ) OPERATOR(pg_catalog.||) CASE WHEN __COMPLETE__ THEN pg_catalog.jsonb_build_object('comment', pg_catalog.col_description(r.oid, a.attnum))
              ELSE '{}'::pg_catalog.jsonb END)
      FROM (SELECT attrelid, attnum, attname, atttypid, atttypmod, attnotnull, attgenerated,
              attidentity, attcollation, pg_catalog.row_number() OVER (ORDER BY attnum) AS position
            FROM pg_catalog.pg_attribute WHERE attrelid OPERATOR(pg_catalog.=) r.oid AND attnum OPERATOR(pg_catalog.>) 0 AND NOT attisdropped) a
      LEFT JOIN pg_catalog.pg_attrdef d ON d.adrelid OPERATOR(pg_catalog.=) a.attrelid AND d.adnum OPERATOR(pg_catalog.=) a.attnum), '{}'::pg_catalog.jsonb),
    'primaryKey', (SELECT pg_catalog.jsonb_build_object('columns', c.columns, 'definition', c.definition)
                   FROM constraints c
                   WHERE c.conrelid OPERATOR(pg_catalog.=) r.oid AND c.contype OPERATOR(pg_catalog.=) 'p'),
    'uniqueConstraints', COALESCE((SELECT pg_catalog.jsonb_object_agg(c.name,
      pg_catalog.jsonb_build_object('columns', c.sql_columns)
      OPERATOR(pg_catalog.||) CASE WHEN __COMPLETE__ THEN pg_catalog.jsonb_build_object('definition', c.definition)
        ELSE '{}'::pg_catalog.jsonb END) FROM constraints c
      WHERE c.conrelid OPERATOR(pg_catalog.=) r.oid AND c.contype OPERATOR(pg_catalog.=) 'u'), '{}'::pg_catalog.jsonb),
    'indexes', (SELECT value FROM relation_indexes WHERE oid OPERATOR(pg_catalog.=) r.oid)
  ) OPERATOR(pg_catalog.||) CASE WHEN __COMPLETE__ THEN pg_catalog.jsonb_build_object(
    'comment', pg_catalog.obj_description(r.oid, 'pg_class'),
    'rowSecurity', pg_catalog.jsonb_build_object(
      'enabled', r.relrowsecurity, 'forced', r.relforcerowsecurity,
      'policies', COALESCE((SELECT pg_catalog.jsonb_object_agg(pg_catalog.quote_ident(p.polname), CASE
        WHEN p.polcmd OPERATOR(pg_catalog.=) 'r' THEN 'select'
        WHEN p.polcmd OPERATOR(pg_catalog.=) 'a' THEN 'insert'
        WHEN p.polcmd OPERATOR(pg_catalog.=) 'w' THEN 'update'
        WHEN p.polcmd OPERATOR(pg_catalog.=) 'd' THEN 'delete'
        ELSE 'all' END)
        FROM pg_catalog.pg_policy p WHERE p.polrelid OPERATOR(pg_catalog.=) r.oid), '{}'::pg_catalog.jsonb),
      'policyDetails', COALESCE((SELECT pg_catalog.jsonb_object_agg(pg_catalog.quote_ident(p.polname), pg_catalog.jsonb_build_object(
        'roles', COALESCE((SELECT pg_catalog.jsonb_agg(role_name ORDER BY role_name)
          FROM (
            SELECT CASE WHEN u.role_oid OPERATOR(pg_catalog.=) 0::pg_catalog.oid THEN 'public'::pg_catalog.name
              ELSE rol.rolname END AS role_name
            FROM pg_catalog.unnest(p.polroles) AS u(role_oid)
            LEFT JOIN pg_catalog.pg_roles rol ON rol.oid OPERATOR(pg_catalog.=) u.role_oid
            WHERE u.role_oid OPERATOR(pg_catalog.=) 0::pg_catalog.oid OR rol.oid IS NOT NULL
          ) policy_roles), '[]'::pg_catalog.jsonb),
        'using', pg_catalog.pg_get_expr(p.polqual, p.polrelid),
        'withCheck', pg_catalog.pg_get_expr(p.polwithcheck, p.polrelid)))
        FROM pg_catalog.pg_policy p WHERE p.polrelid OPERATOR(pg_catalog.=) r.oid), '{}'::pg_catalog.jsonb)),
    'hasDescendants', EXISTS (SELECT 1 FROM pg_catalog.pg_inherits i WHERE i.inhparent OPERATOR(pg_catalog.=) r.oid),
    'physicalPartition', CASE WHEN r.relkind OPERATOR(pg_catalog.=) 'p' THEN (
      SELECT pg_catalog.jsonb_build_object('key', pg_catalog.pg_get_partkeydef(r.oid),
        'defaultOnly', shape.sole_default_child,
        'defaultLeafOnly', shape.sole_default_child AND shape.default_is_leaf)
      FROM (
        SELECT p.partdefid OPERATOR(pg_catalog.<>) 0 AND NOT EXISTS (
          SELECT 1 FROM pg_catalog.pg_inherits i WHERE i.inhparent OPERATOR(pg_catalog.=) p.partrelid AND i.inhrelid OPERATOR(pg_catalog.<>) p.partdefid
        ) AS sole_default_child, EXISTS (
          SELECT 1 FROM pg_catalog.pg_class d WHERE d.oid OPERATOR(pg_catalog.=) p.partdefid AND d.relkind OPERATOR(pg_catalog.<>) 'p'
        ) AS default_is_leaf
        FROM pg_catalog.pg_partitioned_table p WHERE p.partrelid OPERATOR(pg_catalog.=) r.oid
      ) shape
    ) END,
    'foreignKeys', COALESCE((SELECT pg_catalog.jsonb_object_agg(c.name, pg_catalog.jsonb_build_object(
      'columns', c.columns, 'referencedTable', c.referenced_table,
      'referencedColumns', c.referenced_columns, 'onDelete', c.on_delete,
      'onUpdate', c.on_update, 'validated', c.validated, 'deferrable', c.deferrable,
       'definition', c.definition)) FROM constraints c
      WHERE c.conrelid OPERATOR(pg_catalog.=) r.oid AND c.contype OPERATOR(pg_catalog.=) 'f'), '{}'::pg_catalog.jsonb),
    'checkConstraints', COALESCE((SELECT pg_catalog.jsonb_object_agg(c.name, pg_catalog.jsonb_build_object(
      'definition', c.definition, 'validated', c.validated)) FROM constraints c
      WHERE c.conrelid OPERATOR(pg_catalog.=) r.oid AND c.contype OPERATOR(pg_catalog.=) 'c'), '{}'::pg_catalog.jsonb),
    -- tgenabled O and A fire in a normal session. A disabled (D) or replica-only (R) trigger
    -- does not, and pg_get_triggerdef does not say so, so it would read as active.
    'triggers', COALESCE((SELECT pg_catalog.jsonb_object_agg(pg_catalog.quote_ident(t.tgname),
      pg_catalog.jsonb_build_object('definition', pg_catalog.pg_get_triggerdef(t.oid))) FROM pg_catalog.pg_trigger t
      WHERE t.tgrelid OPERATOR(pg_catalog.=) r.oid AND NOT t.tgisinternal AND t.tgenabled OPERATOR(pg_catalog.=) ANY (ARRAY['O', 'A']::pg_catalog."char"[])), '{}'::pg_catalog.jsonb)
  ) OPERATOR(pg_catalog.||) CASE WHEN r.relkind OPERATOR(pg_catalog.=) 'p' THEN pg_catalog.jsonb_build_object(
    'omittedPartitionLeaves', (SELECT pg_catalog.count(*) FROM omitted_partition_nodes leaf
      WHERE leaf.parent_oid OPERATOR(pg_catalog.=) r.oid AND leaf.relkind OPERATOR(pg_catalog.=) 'r')
  ) ELSE '{}'::pg_catalog.jsonb END
    OPERATOR(pg_catalog.||) CASE WHEN r.partition_of IS NULL THEN '{}'::pg_catalog.jsonb
       ELSE pg_catalog.jsonb_build_object('partitionOf', r.partition_of) END
    OPERATOR(pg_catalog.||) CASE WHEN pg_catalog.cardinality(r.inherited_from) OPERATOR(pg_catalog.=) 0 THEN '{}'::pg_catalog.jsonb
       ELSE pg_catalog.jsonb_build_object('inheritedFrom', r.inherited_from) END
  ELSE '{}'::pg_catalog.jsonb END AS value FROM relations r WHERE r.relkind OPERATOR(pg_catalog.=) ANY (ARRAY['r', 'p']::pg_catalog."char"[])
), functions AS (
  -- pg_get_functiondef fails on aggregates and does not describe window functions: prokind f/p only.
  SELECT pg_catalog.quote_ident(p.proname) OPERATOR(pg_catalog.||) '(' OPERATOR(pg_catalog.||) pg_catalog.pg_get_function_identity_arguments(p.oid) OPERATOR(pg_catalog.||) ')' AS key,
    pg_catalog.jsonb_build_object('definition', pg_catalog.pg_get_functiondef(p.oid), 'returnsSet', p.proretset) AS value
  FROM pg_catalog.pg_proc p JOIN selected s ON s.oid OPERATOR(pg_catalog.=) p.pronamespace
  WHERE p.prokind OPERATOR(pg_catalog.=) ANY (ARRAY['f', 'p']::pg_catalog."char"[]) AND NOT EXISTS (SELECT 1 FROM extension_members e
                                                WHERE e.classid OPERATOR(pg_catalog.=) 'pg_catalog.pg_proc'::pg_catalog.regclass AND e.objid OPERATOR(pg_catalog.=) p.oid)
), enums AS (
  -- Keyed by the type as a column renders it (format_type under the same search_path), so a
  -- column's element type always finds its enum, including an external enum directly used by
  -- a selected table's scalar or array column and one named like a pg_catalog type.
  -- Unreferenced external enums and enums reached only through domains stay out.
  -- A zero-label enum is legal, and jsonb_agg of no rows is NULL, so it is coalesced to [].
  SELECT pg_catalog.format_type(t.oid, NULL) AS key, pg_catalog.jsonb_build_object('values', COALESCE((SELECT
    pg_catalog.jsonb_agg(v.enumlabel ORDER BY v.enumsortorder) FROM pg_catalog.pg_enum v WHERE v.enumtypid OPERATOR(pg_catalog.=) t.oid),
    '[]'::pg_catalog.jsonb)) AS value
  FROM pg_catalog.pg_type t
  WHERE t.typtype OPERATOR(pg_catalog.=) 'e' AND (t.typnamespace OPERATOR(pg_catalog.=) (SELECT oid FROM selected) OR EXISTS (
      SELECT 1 FROM pg_catalog.pg_attribute a JOIN relations r ON r.oid OPERATOR(pg_catalog.=) a.attrelid
      JOIN pg_catalog.pg_type column_type ON column_type.oid OPERATOR(pg_catalog.=) a.atttypid
      WHERE (a.atttypid OPERATOR(pg_catalog.=) t.oid OR column_type.typelem OPERATOR(pg_catalog.=) t.oid)
        AND a.attnum OPERATOR(pg_catalog.>) 0 AND NOT a.attisdropped
        AND r.relkind OPERATOR(pg_catalog.=) ANY (ARRAY['r', 'p']::pg_catalog."char"[])))
    AND NOT EXISTS (SELECT 1 FROM extension_members e
                                        WHERE e.classid OPERATOR(pg_catalog.=) 'pg_catalog.pg_type'::pg_catalog.regclass AND e.objid OPERATOR(pg_catalog.=) t.oid)
), extensions AS (
  -- Database-wide, keyed by name: drift in an installed extension or its version shows here.
  -- Objects an extension owns stay excluded from every other section.
  SELECT pg_catalog.quote_ident(e.extname) AS key,
    pg_catalog.jsonb_build_object('schema', n.nspname, 'version', e.extversion) AS value
  FROM pg_catalog.pg_extension e JOIN pg_catalog.pg_namespace n ON n.oid OPERATOR(pg_catalog.=) e.extnamespace
), views AS (
  SELECT pg_catalog.quote_ident(r.relname) AS key, pg_catalog.jsonb_build_object('materialized', r.relkind OPERATOR(pg_catalog.=) 'm',
    'definition', pg_catalog.pg_get_viewdef(r.oid, true), 'comment', pg_catalog.obj_description(r.oid, 'pg_class'),
    'visibleVarcharComparison', (SELECT present FROM varchar_comparison),
    'columns', COALESCE((SELECT pg_catalog.jsonb_object_agg(a.attname, pg_catalog.jsonb_build_object(
      'dataType', pg_catalog.format_type(a.atttypid, a.atttypmod),
      'ordinalPosition', a.position))
      FROM (SELECT attname, atttypid, atttypmod, pg_catalog.row_number() OVER (ORDER BY attnum) AS position
            FROM pg_catalog.pg_attribute WHERE attrelid OPERATOR(pg_catalog.=) r.oid AND attnum OPERATOR(pg_catalog.>) 0 AND NOT attisdropped) a),
      '{}'::pg_catalog.jsonb),
    'indexes', (SELECT value FROM relation_indexes WHERE oid OPERATOR(pg_catalog.=) r.oid)) AS value
  FROM relations r WHERE r.relkind OPERATOR(pg_catalog.=) ANY (ARRAY['v', 'm']::pg_catalog."char"[])
)
SELECT pg_catalog.jsonb_build_object('formatVersion', 2, 'coverage', __COVERAGE__, 'schema', __SCHEMA__,
  'currentDatabase', pg_catalog.current_database(),
  'tables', COALESCE((SELECT pg_catalog.jsonb_object_agg(name, value) FROM tables), '{}'::pg_catalog.jsonb))
  OPERATOR(pg_catalog.||) CASE WHEN __COMPLETE__ THEN pg_catalog.jsonb_build_object(
    'functions', COALESCE((SELECT pg_catalog.jsonb_object_agg(key, value) FROM functions), '{}'::pg_catalog.jsonb),
    'enums', COALESCE((SELECT pg_catalog.jsonb_object_agg(key, value) FROM enums), '{}'::pg_catalog.jsonb),
    'extensions', COALESCE((SELECT pg_catalog.jsonb_object_agg(key, value) FROM extensions), '{}'::pg_catalog.jsonb),
    'views', COALESCE((SELECT pg_catalog.jsonb_object_agg(key, value) FROM views), '{}'::pg_catalog.jsonb)
  ) ELSE '{}'::pg_catalog.jsonb END
  __SEARCH_PATH_EVIDENCE__
WHERE EXISTS (SELECT 1 FROM selected);
