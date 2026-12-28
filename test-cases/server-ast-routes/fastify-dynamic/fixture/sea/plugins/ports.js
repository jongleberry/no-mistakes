const ports = app => {
  app.get('/ports', listPorts)
}
module.exports = ports
