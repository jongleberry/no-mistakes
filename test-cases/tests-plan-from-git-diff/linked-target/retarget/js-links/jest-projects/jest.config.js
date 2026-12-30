module.exports = {
  projects: [
    { displayName: 'linked', roots: ['<rootDir>/alias'], testRegex: '/alias/reader[.]test[.]js$' },
    { displayName: 'direct', roots: ['<rootDir>/real'] },
    { displayName: 'second', roots: ['<rootDir>/other'], testMatch: ['<rootDir>/other/*.test.js'] },
    { displayName: 'ignored', roots: ['<rootDir>/alias'], testPathIgnorePatterns: ['<rootDir>/alias/'] },
  ],
}
