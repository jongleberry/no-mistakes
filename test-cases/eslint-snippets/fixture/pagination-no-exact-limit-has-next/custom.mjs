function page(rows, limit) {
  return { nextPage: rows.length >= limit };
}
