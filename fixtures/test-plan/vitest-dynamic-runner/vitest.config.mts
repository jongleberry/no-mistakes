export default {
  test: {
    projects: [
      { test: { name: 'guarded', include: ['a.test.mts'], runner: process.env.RUNNER } },
      { test: { name: 'plain', include: ['b.test.mts'] } },
    ],
  },
}
