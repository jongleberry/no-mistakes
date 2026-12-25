export function drain(rows: Row[], limit: number) {
  return { hasMore: rows.length === limit };
}

export function helperDrain(rows: Row[]) {
  return { hasMore: rows.length === pageSize() };
}

export function strict(rows: Row[], limit: number) {
  return { hasNextPage: rows.length > limit };
}
