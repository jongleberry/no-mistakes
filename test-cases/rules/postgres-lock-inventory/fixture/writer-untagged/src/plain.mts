import { query } from "@example/db";
import { helper, importedNumber } from "./helpers.mts";

export async function plain(flag) {
  const options = { page: 1, on: true };
  if (flag) options.page = importedNumber;
  options.on = !flag;
  await query(helper(options.page)); // CLEAN
  await query(helper(options.on)); // CLEAN
}
