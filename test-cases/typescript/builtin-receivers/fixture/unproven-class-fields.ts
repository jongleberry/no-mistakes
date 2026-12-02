class Decorated {
  items: string[] = []
  @mutateInstance marker = 0
  run() { this.items.push('decorated') }
}

class ComputedMethod {
  items: string[] = []
  run() {
    class Nested {
      static [(Object.assign(this.items, replacement), 'key')]() {}
    }
    this.items.push('method')
  }
}

class ComputedProperty {
  items: string[] = []
  run() {
    class Nested {
      static [(Object.assign(this.items, replacement), 'key')] = 0
    }
    this.items.push('property')
  }
}

class DecoratedMethod {
  items: string[] = []
  @mutateInstance marker() {}
  run() { this.items.push('decorated method') }
}

class DecoratedAccessor {
  items: string[] = []
  @mutateInstance accessor marker = 0
  run() { this.items.push('decorated accessor') }
}

class ComputedAccessor {
  items: string[] = []
  run() {
    class Nested {
      static accessor [(Object.assign(this.items, replacement), 'key')] = 0
    }
    this.items.push('accessor')
  }
}

class DecoratedStaticMethod {
  items: string[] = []
  run() {
    class Nested {
      @mutateInstance(this.items) static marker() {}
    }
    this.items.push('static method')
  }
}

class DecoratedStaticProperty {
  items: string[] = []
  run() {
    class Nested {
      @mutateInstance(this.items) static marker = 0
    }
    this.items.push('static property')
  }
}

class DecoratedStaticAccessor {
  items: string[] = []
  run() {
    class Nested {
      @mutateInstance(this.items) static accessor marker = 0
    }
    this.items.push('static accessor')
  }
}

class TaggedReceiver {
  items: string[] = []
  update = mutateInstance
  run() {
    this.update`ready`
    this.items.push('job')
  }
}
