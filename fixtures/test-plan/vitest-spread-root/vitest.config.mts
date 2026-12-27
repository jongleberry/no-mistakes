export default {
  test: {
    runner: './root.mts',
    projects: [
      { extends: true, root: './pkg', test: {
        ...(process.env.CI && { runner: './ci.mts' }),
        name: 'parent', include: ['parent.test.mts'],
      } },
    ],
  },
}
