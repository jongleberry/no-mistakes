function makeLoader() {
  return () => import('@fixture/lamp/boot')
}

export const load = makeLoader()
