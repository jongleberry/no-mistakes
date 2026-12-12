export const { status } = await (async function () {
  return import('./local-boot')
}).call(null)
