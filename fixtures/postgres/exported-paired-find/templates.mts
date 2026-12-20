export async function rewrite() {
  const lists = await import(`./templated.mjs`)
  Object.assign(lists.TARGETS[0], { table: 'delta_rows' })
}
