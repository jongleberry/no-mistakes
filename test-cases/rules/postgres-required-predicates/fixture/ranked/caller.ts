import { query } from "@example/db";
import { historical, joined } from "./reports";

export function audit() {
  query(historical());
  query(joined());
}
