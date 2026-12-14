const { enqueue } = require('@sample/jobs')
const { CjsOutbox } = require('./jobs')

class JsCjsSub extends CjsOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 13)
    return ['cjs']
  }
}

new JsCjsSub().run()
