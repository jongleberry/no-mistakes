import { sql } from "@example/db"; /* Configured tags splice fragments; sql-template-strings binds them. */
import { query } from "@example/db";
import { opaqueStatement } from "@example/opaque";
function forward(tx, q, values) { return tx(q, values); }
const gate = runtimeFlag;
const mode = runtimeMode;
const direct = sql`SELECT id FROM users`;
if (gate) direct.append(sql` WHERE id = 1`);
forward(query, direct, direct.append(sql` OFFSET 1`)); // variants: SELECT id FROM users OFFSET 1 | SELECT id FROM users WHERE id = 1 OFFSET 1
const aliased = sql`SELECT id FROM accounts`;
if (gate) aliased.append(sql` WHERE id = 2`);
const alias = aliased;
forward(query, aliased, alias.append(sql` OFFSET 2`)); // variants: SELECT id FROM accounts OFFSET 2 | SELECT id FROM accounts WHERE id = 2 OFFSET 2
const branched = sql`SELECT id FROM branches`;
forward(query, branched, mode ? branched.append(sql` OFFSET 3`) : branched.append(sql` LIMIT 1`)); // variants: SELECT id FROM branches OFFSET 3 | SELECT id FROM branches LIMIT 1
const optional = sql`SELECT id FROM options`;
forward(query, optional, mode && optional.append(sql` OFFSET 4`)); // variants: SELECT id FROM options | SELECT id FROM options OFFSET 4
const escaped = sql`SELECT id FROM escaped_users`;
forward(query, escaped, unknownHelper(escaped)); // opaque
const unaffected = sql`SELECT 6`;
forward(query, unaffected, 0); // unchanged: SELECT 6
forward(query, opaqueStatement, 0); // opaque
