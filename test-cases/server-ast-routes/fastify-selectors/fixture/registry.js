function configure(registry) {
  registry.register(target => {
    target.get('/status', handler)
  }, options)
}
