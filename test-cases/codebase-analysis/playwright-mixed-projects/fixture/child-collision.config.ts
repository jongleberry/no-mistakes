const configure = input => ({ ...input, name: 'web' })
export default configure({
  name: 'mobile',
  projects: [{ name: 'web', testDir: 'desktop' }, { name: 'tablet', testDir: 'tablet' }],
})
