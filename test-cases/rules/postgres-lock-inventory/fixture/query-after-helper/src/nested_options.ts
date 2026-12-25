import { transaction } from "@example/db";
import {
  editWithNestedOptions,
  editWithNestedOptionsOpaque,
  viewWithSpread,
  viewWithSpreadOpaque,
  type Post,
} from "../lib/nested_options_helpers";

export async function cleanSpreadHelper(user: string, post: Post) {
  await transaction(async (query) => {
    const options = { query };
    await viewWithSpread(user, post, options);
  });
}

export async function opaqueSpreadHelper(user: string, post: Post) {
  await transaction(async (query) => {
    const options = { query };
    await viewWithSpreadOpaque(user, post, options);
  });
}

export async function cleanNestedOptionsHelper(
  user: string,
  post: Post,
  changes: { title: string },
) {
  await transaction(async (query) => {
    const options = { query };
    await editWithNestedOptions(user, post, changes, options);
  });
}

export async function opaqueNestedOptionsHelper(
  user: string,
  post: Post,
  changes: { title: string },
) {
  await transaction(async (query) => {
    const options = { query };
    await editWithNestedOptionsOpaque(user, post, changes, options);
  });
}
