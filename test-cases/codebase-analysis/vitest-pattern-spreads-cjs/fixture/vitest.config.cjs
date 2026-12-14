const cjsPatterns = require('./patterns.cjs')
const cjsLists = require('./lists.cjs')

module.exports = {
  test: {
    projects: [
      {
        test: {
          name: 'unit-cjs',
          include: [...cjsPatterns, ...cjsLists.grouped],
        },
      },
      {
        test: {
          name: 'unit-data',
          include: ['tests/**/*.test.mts'],
          exclude: [...cjsPatterns, ...cjsLists.grouped],
        },
      },
    ],
  },
}
