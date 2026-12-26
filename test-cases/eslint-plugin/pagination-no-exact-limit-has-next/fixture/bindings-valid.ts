export function batch(rows: Row[], limit: number, result: Result) {
  const hasMore = rows.length > limit;
  result.hasMore = rows.length === limit;
  const hasNextPage = rows.length === limit;
  return { hasMore: rows.length === 100, hasNextPage };
}
