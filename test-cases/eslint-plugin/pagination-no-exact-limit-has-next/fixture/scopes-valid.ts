export function unverified(rows: Row[], options: Options, limit: number, result: Result) {
  const hasMore = rows.length === limit;
  result.hasNextPage = rows.length === options.pagination.limit;
  return { hasNextPage: rows.length === options.pagination.limit, hasMore };
}

export function assignments(rows: Row[], limit: number) {
  let hasMore: boolean;
  hasMore = rows.length === limit;
  return hasMore;
}

export function strict(rows: Row[], limit: number) {
  const hasNextPage = rows.length > limit;
  return { hasMore: rows.length > limit };
}
