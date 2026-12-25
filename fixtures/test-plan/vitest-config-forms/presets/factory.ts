export const project = (name: string) => ({
  test: { name, include: [`${name}/**/*.check.ts`] },
})
