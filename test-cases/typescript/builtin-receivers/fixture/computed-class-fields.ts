class Runner {
  items: string[] = []
  text: string = ''
  pending: Promise<string>
  queue: { push(job: string): void } = { push(_job: string) {} }
  loose = []
  dyn: string
  static hidden: string[] = [];
  [computedKey]: string = '';
  dup: string = ''
  dup: string = ''
  conflict: string = ''
  conflict: number = 0
  read = () => this.items.map((item: string) => item)
  run() {
    this.items.map((item: string) => item)
    this.text.replace('a', 'b')
    this.dyn.trim()
    this.dyn.map((item: string) => item)
    this.pending.then(() => 1)
    this.queue.push('job')
    this.loose.push(1)
    this.hidden.push(1)
    this.dup.trim()
    this.conflict.trim()
    function nested() { this.items.map((item: string) => item) }
    class Inner extends this.items.slice() {
      [this.text.trim()] = 1
      static items = { map: enqueue }
      static result = this.items.map(job)
      static { this.items.map(job) }
    }
  }
  wrapped() {
    return withTx(async (query: string) => {
      this.items.map((item: string) => item)
    })
  }
  static stat() { this.items.map((item: string) => item) }
}
class Child { run() { this.items.map((item: string) => item) } }

class NestedStaticMethod {
  items: string[] = []
  run() {
    class Inner {
      static [(escape(this.items), 'method')]() {}
    }
    this.items.push('method')
  }
}

class NestedStaticField {
  items: string[] = []
  run() {
    class Inner {
      static [(escape(this.items), 'field')] = 0
    }
    this.items.push('field')
  }
}

class NestedStaticAccessor {
  items: string[] = []
  run() {
    class Inner {
      static accessor [(escape(this.items), 'accessor')] = 0
    }
    this.items.push('accessor')
  }
}
