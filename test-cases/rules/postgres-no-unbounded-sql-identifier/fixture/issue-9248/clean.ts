import { query } from "@example/db";

const SORTS = ["name", "created_at"] as const;
type Sort = "name" | "created_at";
type MaybeSort = Sort | null;
const DEFAULT_SORT = "name";
declare function readBucket(): number;
enum SortEnum {
  Name = "name",
  Created = "created_at",
}

export const required = (sort: Sort) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const optionalFallback = (sort?: Sort) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const optionalBare = (sort?: Sort) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const optionalInline = (sort?: "name" | "created_at") =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const defaultedLiteral = (sort: Sort = "name") =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedInline = (sort: "name" | "created_at" = "name") =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const nullable = (sort: Sort | null) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const undefinable = (sort: Sort | undefined) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const nullableAndUndefinable = (sort: Sort | null | undefined) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const nullableInline = (sort: "name" | "created_at" | null) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const nullableDefaultNull = (sort: Sort | null = null) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const undefinableDefaultUndefined = (sort: Sort | undefined = undefined) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const nullableAlias = (sort: MaybeSort) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export const nullableTuple = (sort?: (typeof SORTS)[number] | null) =>
  query(`SELECT id FROM orders ORDER BY ${sort ?? "name"}`);

export function copiedOptional(sort?: Sort) {
  const column = sort ?? "name";
  return query(`SELECT id FROM orders ORDER BY ${column}`);
}

export function copiedNullable(sort: Sort | null) {
  const column = sort ?? "name";
  return query(`SELECT id FROM orders ORDER BY ${column}`);
}

export function copiedDefaulted(sort: Sort = "name") {
  const column = sort;
  return query(`SELECT id FROM orders ORDER BY ${column}`);
}

export const defaultedConst = (sort: Sort = DEFAULT_SORT) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedClosedParam = (primary: Sort, sort: Sort = primary) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedClosedFallback = (primary?: Sort, sort: Sort = primary ?? "name") =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedConditionalLiteral = (flag: boolean, sort: Sort = flag ? "name" : "created_at") =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const defaultedConditionalClosed = (flag: boolean, primary: Sort, sort: Sort = flag ? primary : "name") =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);

export const nullableAssertion = (sort: Sort | null) =>
  query(`SELECT id FROM orders ORDER BY ${(sort as (Sort | null)) ?? "name"}`);

export const nullableNumber = (bucket: number | null) =>
  query(`SELECT id FROM events_${bucket ?? 0}`);

export const defaultedNumber = (bucket: number = 0) =>
  query(`SELECT id FROM events_${bucket}`);

export const defaultedComputedNumber = (year: number = new Date().getUTCFullYear()) =>
  query(`SELECT id FROM events_${year}`);

export const defaultedOpenNumber = (bucket: number = readBucket()) =>
  query(`SELECT id FROM events_${bucket}`);

export const defaultedNullableComputedNumber = (bucket: number | null = readBucket()) =>
  query(`SELECT id FROM events_${bucket ?? 0}`);

export const defaultedEnumMember = (sort: SortEnum = SortEnum.Name) =>
  query(`SELECT id FROM orders ORDER BY ${sort}`);
