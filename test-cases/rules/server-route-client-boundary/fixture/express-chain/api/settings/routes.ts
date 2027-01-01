import express from 'express';

const app = express();
app.use(express.json()).get('env');
app.set('store', new Map());
app.get('store').get('/settings', () => true);

function store() {
  return new Map();
}
store().get('theme');
