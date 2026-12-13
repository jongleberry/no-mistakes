const configure = input => ({ ...input, name: 'web' })
module.exports = configure({
  name: 'mobile',
  projects: [{ name: 'web', testDir: 'desktop' }, { name: 'tablet', testDir: 'tablet' }],
})
