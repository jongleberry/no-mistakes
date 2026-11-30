class Handler {
  @logged()
  @bound()
  handle(ready: boolean) {
    return ready ? "ready" : "waiting";
  }
}
