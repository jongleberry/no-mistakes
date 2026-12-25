import { query } from "@example/db";
import { filterFor } from "@example/sql";

// Each constant chooses between two uses of the one before it.
// `chained-quiet.mts` has the twins of these cases.
export async function sameText(id: string, old: boolean) {
  const q0 = `UPDATE events SET payload = ${filterFor(id)} WHERE id = 1`;
  const q1 = old ? q0 : q0;
  const q2 = old ? q1 : q1;
  const q3 = old ? q2 : q2;
  const q4 = old ? q3 : q3;
  const q5 = old ? q4 : q4;
  const q6 = old ? q5 : q5;
  const q7 = old ? q6 : q6;
  const q8 = old ? q7 : q7;
  const q9 = old ? q8 : q8;
  const q10 = old ? q9 : q9;
  const q11 = old ? q10 : q10;
  const q12 = old ? q11 : q11;
  const q13 = old ? q12 : q12;
  const q14 = old ? q13 : q13;
  const q15 = old ? q14 : q14;
  const q16 = old ? q15 : q15;
  const q17 = old ? q16 : q16;
  const q18 = old ? q17 : q17;
  const q19 = old ? q18 : q18;
  const q20 = old ? q19 : q19;
  const q21 = old ? q20 : q20;
  const q22 = old ? q21 : q21;
  const q23 = old ? q22 : q22;
  const q24 = old ? q23 : q23;
  const q25 = old ? q24 : q24;
  await query(q25);
  await query({ text: q25, values: [] });
}

// More ways to write the query than are kept, so it counts as not read.
export async function tooManyTexts(id: string, old: boolean) {
  const q0 = `UPDATE articles SET title = ${filterFor(id)} WHERE id > 0`;
  const q1 = old ? [q0, "AND id <> 1"].join(" ") : q0;
  const q2 = old ? [q1, "AND id <> 2"].join(" ") : q1;
  const q3 = old ? [q2, "AND id <> 3"].join(" ") : q2;
  const q4 = old ? [q3, "AND id <> 4"].join(" ") : q3;
  const q5 = old ? [q4, "AND id <> 5"].join(" ") : q4;
  const q6 = old ? [q5, "AND id <> 6"].join(" ") : q5;
  const q7 = old ? [q6, "AND id <> 7"].join(" ") : q6;
  const q8 = old ? [q7, "AND id <> 8"].join(" ") : q7;
  await query(q8);
  await query({ text: q8, values: [] });
}
