import sql from "sql-template-strings";
import { read } from "db";

function either(flag: boolean) {
  const q = sql`SELECT * FROM either_tiles`;
  if (!flag) q.append(sql` WHERE visible`);
  else q.append(sql` WHERE pale`);
  q.append(sql` ORDER BY tint`);
  read(q);
}

function skip(flag: boolean) {
  const q = sql`SELECT * FROM skip_tiles`;
  if (flag) return;
  else q.append(sql` WHERE visible`);
  read(q);
}

function pair(flag: boolean, pale: boolean) {
  const q = sql`SELECT * FROM pair_tiles`;
  if (flag) q.append(sql` WHERE visible`);
  if (pale) q.append(sql` WHERE pale`);
  read(q);
}

function nested(flag: boolean, pale: boolean) {
  const q = sql`SELECT * FROM nested_tiles`;
  if (flag) {
    if (pale) q.append(sql` WHERE visible`);
  }
  read(q);
}

function choice(flag: boolean) {
  const q = sql`SELECT * FROM choice_tiles`;
  flag ? q.append(sql` WHERE visible`) : q.append(sql` WHERE pale`);
  read(q);
}

function fallback(flag: boolean = false) {
  const q = sql`SELECT * FROM fallback_tiles`;
  if (flag) q.append(sql` WHERE visible`);
  read(q);
}

function pattern({ flag }: { flag: boolean }) {
  const q = sql`SELECT * FROM pattern_tiles`;
  if (flag) q.append(sql` WHERE visible`);
  read(q);
}

function shadow(flag: boolean) {
  const q = sql`SELECT * FROM shadow_tiles`;
  {
    const flag = opaque();
    if (flag) q.append(sql` WHERE visible`);
  }
  read(q);
}

function changed(flag: boolean) {
  const q = sql`SELECT * FROM changed_tiles`;
  flag = !flag;
  if (flag) q.append(sql` WHERE visible`);
  read(q);
}

function same(flag: boolean) {
  const q = sql`SELECT * FROM same_tiles`;
  if (flag) q.append(sql` WHERE visible`);
  else q.append(sql` WHERE visible`);
  read(q);
}

function other(flag: boolean) {
  const q = sql`SELECT * FROM other_tiles`;
  if (opaque(flag)) q.append(sql` WHERE visible`);
  read(q);
}

function unknown(flag: string) {
  const q = sql`SELECT * FROM unknown_tiles`;
  if (flag) q.append(sql` WHERE visible`);
  read(q);
}

function alias(flag: boolean) {
  const q = sql`SELECT * FROM alias_tiles`;
  const copy = flag;
  if (copy) q.append(sql` WHERE visible`);
  read(q);
}

function enclosing(flag: boolean) {
  return () => {
    const q = sql`SELECT * FROM inner_tiles`;
    if (flag) q.append(sql` WHERE visible`);
    read(q);
  };
}

function compound(flag: boolean) {
  const q = sql`SELECT * FROM compound_tiles`;
  if (!!flag) q.append(sql` WHERE visible`);
  read(q);
}
