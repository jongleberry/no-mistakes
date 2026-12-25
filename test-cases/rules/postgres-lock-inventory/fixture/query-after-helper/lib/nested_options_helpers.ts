import { query, type QueryExecutor } from "@example/db";
import { opaqueHelper } from "@other/pkg";

export interface QueryOptions {
  query?: QueryExecutor;
  includeOwn?: boolean;
}

export interface Post {
  id: string;
  title: string;
}

export async function canView(
  _user: string,
  post: Post,
  access: QueryOptions,
) {
  await query("SELECT id FROM items WHERE id = $1", [post.id], access);
}

export async function assertAllowed(input: {
  id: string;
  user: string;
  options: QueryOptions;
  updates: { title: string };
}) {
  await query("SELECT id FROM items WHERE id = $1", [input.id], input.options);
}

export async function canViewOpaque(
  user: string,
  post: Post,
  access: QueryOptions,
) {
  await opaqueHelper(user, post.id, access);
}

export async function assertAllowedOpaque(input: {
  id: string;
  user: string;
  options: QueryOptions;
  updates: { title: string };
}) {
  await opaqueHelper(input.id, input.options);
}

export async function viewWithSpread(
  user: string,
  post: Post,
  options: QueryOptions,
) {
  const access = { ...options, includeOwn: true };
  await canView(user, post, access);
}

export async function viewWithSpreadOpaque(
  user: string,
  post: Post,
  options: QueryOptions,
) {
  const access = { ...options, includeOwn: true };
  await canViewOpaque(user, post, access);
}

export async function editWithNestedOptions(
  user: string,
  post: Post,
  changes: { title: string },
  options: QueryOptions,
) {
  await assertAllowed({
    id: post.id,
    user,
    options,
    updates: { title: changes.title },
  });
}

export async function editWithNestedOptionsOpaque(
  user: string,
  post: Post,
  changes: { title: string },
  options: QueryOptions,
) {
  await assertAllowedOpaque({
    id: post.id,
    user,
    options,
    updates: { title: changes.title },
  });
}
