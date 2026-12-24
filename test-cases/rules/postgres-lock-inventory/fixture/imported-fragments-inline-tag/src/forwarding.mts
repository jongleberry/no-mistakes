import type { SQLStatement } from "sql-template-strings";
import { appended, filtered, gated, listed, named, positional, scoped, spread, type Options } from "./fragments.mts";

// Helpers that only hand their values to a helper of another module.
export function forwardScoped({ ownerId, filter }: Options) {
  return scoped({ ownerId, filter });
}
export function forwardFiltered({ filter }: { filter: SQLStatement }) {
  return filtered({ filter });
}
export function forwardAppended({ filter }: { filter: SQLStatement }) {
  return appended({ filter });
}
interface Filter {
  filter: SQLStatement;
}
export function forwardPositional({ filter }: Filter) {
  return positional(filter);
}
export function forwardListed({ filters }: { filters: SQLStatement[] }) {
  return listed(filters);
}
export function forwardNamed({ ownerId, filter }: Options) {
  return named({ ownerId, filter });
}
export function forwardSpread(options: Options) {
  return spread(options);
}
export function forwardGated({ status }: { status: string }) {
  return gated({ status });
}
