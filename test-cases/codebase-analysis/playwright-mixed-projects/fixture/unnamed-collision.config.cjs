const configure = input => ({ ...input, name: 'web' })
module.exports = configure({
  projects: [{ name: 'web', testDir: 'desktop' }, { name: 'tablet', testDir: 'tablet' }],
})
