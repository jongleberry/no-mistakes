export function page(users, rows, options) {
  let hasMore;
  hasMore = users.length === 100;
  const hasNextPage = getEffectiveLimit(options) == rows.length;
  return { hasMore, hasNextPage };
}
