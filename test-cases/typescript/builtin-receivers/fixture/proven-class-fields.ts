class Runner {
  items: string[] = []
  text: string = ''
  pending: Promise<string>
  missing: string
  static hidden: string[] = []

  run() {
    this.items.map(item => item)
    this.text.replace('a', 'b')
    this.pending.then(() => 1)
    this.missing.trim()
    this.hidden.push(1)
    return withTx(() => this.items.map(item => item))
  }

  static run() {
    this.items.map(item => item)
  }
}
