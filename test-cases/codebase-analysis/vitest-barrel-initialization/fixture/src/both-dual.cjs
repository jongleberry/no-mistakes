'use strict'
const imported = import('@fixture/lamp/dual')
const { status } = require('@fixture/lamp/dual')
module.exports = { bothStatus: status, imported }
