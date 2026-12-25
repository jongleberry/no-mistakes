import { query } from "@example/db";

type Sort = "name" | "created_at";
declare function readSort(): Sort;
declare const openObj: { sort: Sort };
declare const unknownDefault: Sort;
let mutableSort = readSort();

export const openOptional = (sort?: string) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const openDefaulted = (sort: string = "name") =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const openNullable = (sort: string | null) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const mixedUnionNullable = (sort: "name" | string | null) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const unresolvedOptional = (sort?: MissingSort) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const openFallback = (sort?: Sort, other: string = "") =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? other}`);

export function copiedOpenFallback(sort?: Sort, other: string = "") {
  const column = sort ?? other;
  return query(`SELECT id FROM orders ORDER BY ${column}`);
}

export const defaultedCall = (sort: Sort = readSort()) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedOpenParam = (other: string, sort: Sort = other as Sort) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedOpenFallback = (other: string, sort: Sort = (other as Sort) ?? "name") =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedConditionalCall = (flag: boolean, sort: Sort = flag ? "name" : readSort()) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedEnv = (sort: Sort = process.env.SORT as Sort) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedMutableBinding = (sort: Sort = mutableSort) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedUnboundGlobal = (sort: Sort = unknownDefault) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedCycle = (a: Sort = b, b: Sort = a) =>
  query(`SELECT id FROM orders ORDER BY ${a}`);

export function reassignedOptional(sort?: Sort) {
  sort = readSort();
  return query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);
}

export function reassignedDefaulted(sort: Sort = "name") {
  sort = readSort();
  return query(`SELECT id FROM orders ORDER BY ${sort}`);
}

export const widenedOptional = (sort?: Sort) =>
  query(`SELECT id FROM orders ORDER BY ${sort as string}`);

export const widenedNullable = (sort: Sort | null) =>
  query(`SELECT id FROM orders ORDER BY ${sort as string}`);

export const widenedDefaulted = (sort: Sort = "name") =>
  query(`SELECT id FROM orders ORDER BY ${sort as string}`);

export function widenedCopiedOptional(sort?: Sort) {
  const column = (sort ?? "name") as string;
  return query(`SELECT id FROM orders ORDER BY ${column}`);
}

export const defaultedOpenMember = (sort: Sort = openObj.sort) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);
