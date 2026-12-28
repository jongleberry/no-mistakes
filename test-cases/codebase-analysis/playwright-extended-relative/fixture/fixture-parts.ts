export const replacement: any = {
  page: async ({ page }, use) => { await use(page) },
}
