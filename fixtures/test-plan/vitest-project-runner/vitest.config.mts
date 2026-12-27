export default {
  test: {
    projects: [
      { test: { name: 'guarded', include: ['a.test.mts'], runner: './guard.mts' } },
      { test: { name: 'plain', include: ['b.test.mts'] } },
    ],
  },
}
