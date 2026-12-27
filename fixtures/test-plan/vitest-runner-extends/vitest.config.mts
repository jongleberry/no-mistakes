export default {
  test: {
    runner: './guard.mts',
    setupFiles: ['./setup.mts'],
    globalSetup: './global.mts',
    projects: [
      { extends: process.env.INHERIT === '1', test: { name: 'owner', include: ['a.test.mts'] } },
      { extends: false, test: { name: 'plain', include: ['b.test.mts'] } },
    ],
  },
}
