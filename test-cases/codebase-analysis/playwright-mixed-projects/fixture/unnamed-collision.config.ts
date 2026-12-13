const configure = input => ({ ...input, name: 'web' })
export default configure({
  projects: [{ name: 'web', testDir: 'desktop' }, { name: 'tablet', testDir: 'tablet' }],
})
