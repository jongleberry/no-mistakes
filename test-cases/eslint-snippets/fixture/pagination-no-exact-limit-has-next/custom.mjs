async function page(limit) {
  const rows = await findRows({ limit });
  return { nextPage: rows.length >= limit };
}
