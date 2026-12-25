const { parseSql } = require('@example/parser');
const assert = require('node:assert/strict');

parseSql('SELECT id FROM users');
assert.equal('x', 'SELECT id FROM users');
const unexempt = 'SELECT id FROM users';

module.exports = { unexempt };
