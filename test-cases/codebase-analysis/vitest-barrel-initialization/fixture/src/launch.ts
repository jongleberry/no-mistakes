class Launch {
  ready = import('@fixture/lamp/boot')
}

export const running = await new Launch().ready
