# Predicate matrix

Each row in `expected.json` gives a predicate, an index case, then the results
for direct, derived, CTE, UNION ALL, TABLE, UPDATE FROM and DELETE USING.
Row N corresponds to statement N in each SQL file. C means covered, M means
missing and U means unanalyzable. The table has 18 predicates, 10 index cases
and 7 positions, for 1,260 checks.

The TABLE arm has no local WHERE. Other indirect positions have both a local
filter and an outer filter or join. An unproven local lookup stays uncertain
in those positions. The partial case adds its required boolean condition.
The expression case indexes lower(name) and name::integer. The collation and
operator class cases vary the text key and leave the other keys ordinary.
The synthetic catalog includes access methods without a known operator class
to exercise uncertainty about extension operators.
