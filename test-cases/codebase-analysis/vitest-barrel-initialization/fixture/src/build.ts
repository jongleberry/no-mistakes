class Light {
  accessor setting = require('./brightness.cjs')
}

export function build() {
  return new Light()
}
