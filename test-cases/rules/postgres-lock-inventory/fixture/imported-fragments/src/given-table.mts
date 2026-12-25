import sql from "sql-template-strings";
import { query } from "@example/db";
import {
  badDefault,
  badFieldDefault,
  type Context,
  defaultBranch,
  defaultBranchLocked,
  defaultFragObj,
  defaultFragObjLocked,
  defaultObjBranch,
  defaultObjBranchLocked,
  defaultPlain,
  defaultPlainLocked,
  filteredBy,
  lockedFilteredBy,
  lockedOrderBy,
  logWholeContext,
  nextOrder,
  oneBranch,
  oneBranchLocked,
  onePlain,
  onePlainLocked,
  optionalBranch,
  optionalBranchLocked,
  optionalPlain,
  optionalPlainLocked,
  orderBy,
  ordersWhere,
  severalBranch,
  severalBranchLocked,
  severalPlain,
  severalPlainLocked,
  wholeObjBranch,
  wholeObjBranchLocked,
  wrapDefault,
  wrapDefaultBranch,
  wrapObjDefault,
  wrapObjDefaultBranch,
  wrapObject,
  wrapObjectBranch,
  wrapOne,
  wrapOneBranch,
  wrapOptional,
  wrapOptionalBranch,
  wrapSeveral,
  wrapSeveralBranch,
  wrapWholeObject,
  wrapWholeObjectBranch,
} from "./given-table-helpers.mts";

// Helper shapes (clean twin beside locking twin) followed by wrapSeveral(s, context).
export async function helperShapeTable(id: string, status: string, context: Context) {
  const s1 = onePlain(id);
  wrapSeveral(s1, context);
  await query(s1); // CLEAN
  const s2 = onePlainLocked(id);
  wrapSeveral(s2, context);
  await query(s2); // LOCK
  const s3 = oneBranch(id);
  wrapSeveral(s3, context);
  await query(s3); // CLEAN
  const s4 = oneBranchLocked(id);
  wrapSeveral(s4, context);
  await query(s4); // LOCK

  const s5 = severalPlain(id, status);
  wrapSeveral(s5, context);
  await query(s5); // CLEAN
  const s6 = severalPlainLocked(id, status);
  wrapSeveral(s6, context);
  await query(s6); // LOCK
  const s7 = severalBranch(id, status);
  wrapSeveral(s7, context);
  await query(s7); // CLEAN
  const s8 = severalBranchLocked(id, status);
  wrapSeveral(s8, context);
  await query(s8); // LOCK

  const s9 = optionalPlain(id);
  wrapSeveral(s9, context);
  await query(s9); // CLEAN
  const s10 = optionalPlainLocked(id);
  wrapSeveral(s10, context);
  await query(s10); // LOCK
  const s11 = optionalBranch(id, status);
  wrapSeveral(s11, context);
  await query(s11); // CLEAN
  const s12 = optionalBranchLocked(id, status);
  wrapSeveral(s12, context);
  await query(s12); // LOCK

  const s13 = orderBy({ id });
  wrapSeveral(s13, context);
  await query(s13); // CLEAN
  const s14 = lockedOrderBy({ id });
  wrapSeveral(s14, context);
  await query(s14); // LOCK
  const s15 = filteredBy({ id, status });
  wrapSeveral(s15, context);
  await query(s15); // CLEAN
  const s16 = lockedFilteredBy({ id, status });
  wrapSeveral(s16, context);
  await query(s16); // LOCK
  const s17 = nextOrder({ id, exclusive: false });
  wrapSeveral(s17, context);
  await query(s17); // CLEAN
  const s18 = nextOrder({ id, exclusive: true });
  wrapSeveral(s18, context);
  await query(s18); // LOCK
  const s19 = wholeObjBranch({ id, status });
  wrapSeveral(s19, context);
  await query(s19); // CLEAN
  const s20 = wholeObjBranchLocked({ id, status });
  wrapSeveral(s20, context);
  await query(s20); // LOCK
  const s21 = ordersWhere({ id, tail: sql` ORDER BY id` });
  wrapSeveral(s21, context);
  await query(s21); // CLEAN
  const s22 = ordersWhere({ id, tail: sql` FOR UPDATE` }); // LOCK
  wrapSeveral(s22, context);
  await query(s22);

  const s23 = defaultPlain(id);
  wrapSeveral(s23, context);
  await query(s23); // CLEAN
  const s24 = defaultPlainLocked(id);
  wrapSeveral(s24, context);
  await query(s24); // LOCK
  const s25 = defaultBranch(id);
  wrapSeveral(s25, context);
  await query(s25); // CLEAN
  const s26 = defaultBranchLocked(id);
  wrapSeveral(s26, context);
  await query(s26); // LOCK
  const s27 = defaultObjBranch({ id });
  wrapSeveral(s27, context);
  await query(s27); // CLEAN
  const s28 = defaultObjBranchLocked({ id });
  wrapSeveral(s28, context);
  await query(s28); // LOCK
  const s29 = defaultFragObj({ id });
  wrapSeveral(s29, context);
  await query(s29); // CLEAN
  const s30 = defaultFragObjLocked({ id });
  wrapSeveral(s30, context);
  await query(s30); // LOCK
}

// Entry-object wrappers on nextOrder, filteredBy, and ordersWhere.
export async function entryWrapperTable(id: string, status: string, context: Context) {
  const c1 = filteredBy({ id, status });
  wrapObject({ statement: c1, context });
  wrapWholeObject({ statement: c1, context });
  await query(c1); // CLEAN
  const l1 = lockedFilteredBy({ id, status });
  wrapObject({ statement: l1, context });
  wrapWholeObject({ statement: l1, context });
  await query(l1); // LOCK
  const l2 = nextOrder({ id, exclusive: true });
  wrapObject({ statement: l2, context });
  wrapWholeObject({ statement: l2, context });
  await query(l2); // LOCK
  const c2 = ordersWhere({ id, tail: sql` ORDER BY id` });
  wrapObject({ statement: c2, context });
  wrapWholeObject({ statement: c2, context });
  await query(c2); // CLEAN
  const l3 = ordersWhere({ id, tail: sql` FOR UPDATE` }); // LOCK
  wrapObject({ statement: l3, context });
  wrapWholeObject({ statement: l3, context });
  await query(l3);
}

// Wrapper shapes (each clean twin beside locking twin) on strict destructured-branch helpers.
export async function wrapperShapeTable(id: string, status: string, context: Context) {
  const w1 = filteredBy({ id, status });
  wrapOne(w1);
  wrapOneBranch(w1);
  await query(w1); // CLEAN
  const w2 = lockedFilteredBy({ id, status });
  wrapOne(w2);
  wrapOneBranch(w2);
  await query(w2); // LOCK

  const w3 = filteredBy({ id, status });
  wrapSeveral(w3, context);
  wrapSeveralBranch(w3, context);
  await query(w3); // CLEAN
  const w4 = lockedFilteredBy({ id, status });
  wrapSeveral(w4, context);
  wrapSeveralBranch(w4, context);
  await query(w4); // LOCK

  const w5 = filteredBy({ id, status });
  wrapOptional(w5);
  wrapOptional(w5, context);
  wrapOptionalBranch(w5);
  wrapOptionalBranch(w5, context);
  await query(w5); // CLEAN
  const w6 = lockedFilteredBy({ id, status });
  wrapOptional(w6);
  wrapOptionalBranch(w6, context);
  await query(w6); // LOCK

  const w7 = filteredBy({ id, status });
  wrapObject({ statement: w7, context });
  wrapObjectBranch({ statement: w7, context });
  wrapWholeObject({ statement: w7, context });
  wrapWholeObjectBranch({ statement: w7, context });
  await query(w7); // CLEAN
  const w8 = lockedFilteredBy({ id, status });
  wrapObject({ statement: w8, context });
  wrapObjectBranch({ statement: w8, context });
  wrapWholeObject({ statement: w8, context });
  wrapWholeObjectBranch({ statement: w8, context });
  await query(w8); // LOCK

  const w9 = filteredBy({ id, status });
  wrapDefault(w9);
  wrapDefaultBranch(w9);
  wrapObjDefault({ statement: w9 });
  wrapObjDefaultBranch({ statement: w9 });
  await query(w9); // CLEAN
  const w10 = lockedFilteredBy({ id, status });
  wrapDefault(w10);
  wrapDefaultBranch(w10);
  wrapObjDefault({ statement: w10 });
  wrapObjDefaultBranch({ statement: w10 });
  await query(w10); // LOCK
}

// Soundness gaps: builder leaking into context or non-plain default stays unresolved.
export async function wrapperGaps(id: string, status: string, context: Context) {
  const g1 = filteredBy({ id, status });
  logWholeContext(g1, { requestId: context.requestId, extra: g1 });
  await query(g1); // GAP
  const g2 = filteredBy({ id, status });
  wrapSeveral(g2, { requestId: g2 as unknown as string });
  await query(g2); // GAP
  const g3 = filteredBy({ id, status });
  wrapWholeObject({ statement: g3, context: { requestId: g3 as unknown as string } });
  await query(g3); // GAP
  const g4 = filteredBy({ id, status });
  badDefault(g4);
  await query(g4); // GAP
  const g5 = filteredBy({ id, status });
  badFieldDefault({ statement: g5 });
  await query(g5); // GAP
}
