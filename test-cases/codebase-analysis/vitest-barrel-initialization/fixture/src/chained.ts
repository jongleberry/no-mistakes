function loadBoot() {
  return import('@fixture/lamp/boot')
}

export const boot = await Promise.resolve().then(loadBoot)
