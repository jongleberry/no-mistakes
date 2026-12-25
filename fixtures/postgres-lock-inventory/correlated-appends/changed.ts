import { read } from "@example/db";
import sql from "sql-template-strings";

// None of these `FOR UPDATE`s is ruled out, so each one is still a lock.
declare function touch(value?: unknown): void;
declare function next(): boolean;
declare let shared: boolean;

export async function reassigned(p: string | undefined) {
  const query = sql`SELECT id FROM reassigned`;
  if (p) {
    p = undefined;
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function logicallyAssigned(p: boolean) {
  const query = sql`SELECT id FROM logically_assigned`;
  if (!p) {
    p ||= next();
    if (p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function patternAssigned(p: boolean, values: boolean[]) {
  const query = sql`SELECT id FROM pattern_assigned`;
  if (p) {
    [p] = values;
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function propertyPatternAssigned(p: boolean, value: { p: boolean }) {
  const query = sql`SELECT id FROM property_pattern_assigned`;
  if (p) {
    ({ p } = value);
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function loopAssigned(p: boolean, values: boolean[]) {
  const query = sql`SELECT id FROM loop_assigned`;
  if (p) {
    for (p of values);
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function redeclared(p: boolean) {
  const query = sql`SELECT id FROM redeclared`;
  if (p) {
    var p = next();
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function closureAssigned(p: boolean) {
  const clear = () => {
    p = false;
  };
  const query = sql`SELECT id FROM closure_assigned`;
  if (p) {
    clear();
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function localChanged(flag: boolean) {
  let p = next();
  const query = sql`SELECT id FROM local_changed`;
  if (p) {
    if (flag) p = false;
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function moduleValue() {
  const query = sql`SELECT id FROM module_value`;
  if (shared) {
    touch();
    if (!shared) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function property(o: { p: boolean }) {
  const query = sql`SELECT id FROM property`;
  if (o.p) {
    touch(o);
    if (!o.p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function propertyComparison(o: { p?: string }) {
  const query = sql`SELECT id FROM property_comparison`;
  if (o.p !== undefined) {
    touch(o);
    if (o.p === undefined) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function calledTwice() {
  const query = sql`SELECT id FROM called_twice`;
  if (next()) {
    if (!next()) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function argumentsWritten(p: boolean) {
  const query = sql`SELECT id FROM arguments_written`;
  if (p) {
    arguments[0] = false;
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function evaluated(p: boolean) {
  const query = sql`SELECT id FROM evaluated`;
  if (p) {
    eval("p = false");
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

// Truth and `undefined` differ: `""` is falsy and defined.
export async function truthAndUndefined(p: string | undefined) {
  const query = sql`SELECT id FROM truth_and_undefined`;
  if (!p) {
    if (p !== undefined) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function undefinedAndNull(p: string | null | undefined) {
  const query = sql`SELECT id FROM undefined_and_null`;
  if (p !== undefined) {
    if (p === null) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function otherComparison(p: boolean | string) {
  const query = sql`SELECT id FROM other_comparison`;
  if (p) {
    if (p !== true) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function shadowedUndefined(p: string, undefined: string) {
  const query = sql`SELECT id FROM shadowed_undefined`;
  if (p === undefined) {
    if (p !== undefined) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function voidSpelling(p: string | undefined) {
  const query = sql`SELECT id FROM void_spelling`;
  if (p === undefined) {
    if (p !== void 0) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function unwrittenLet() {
  let p = next();
  const query = sql`SELECT id FROM unwritten_let`;
  if (p) {
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function typeofTest(p: string | undefined) {
  const query = sql`SELECT id FROM typeof_test`;
  if (typeof p === "undefined") {
    if (p !== undefined) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function compoundTest(p: boolean, q: boolean) {
  const query = sql`SELECT id FROM compound_test`;
  if (p && q) {
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function switched(p: string | undefined) {
  const query = sql`SELECT id FROM switched`;
  switch (p) {
    case undefined:
      if (p !== undefined) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function destructuredConst(o: { p: boolean }) {
  const { p } = o;
  const query = sql`SELECT id FROM destructured_const`;
  if (p) {
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}
