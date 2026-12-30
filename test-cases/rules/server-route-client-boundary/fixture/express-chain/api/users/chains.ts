import express from 'express';

const app = express();
const router = express.Router();
const handler = (_req, res) => res.sendStatus(200);

app.set('view engine', 'pug').get('/users', handler);
app.use(express.json()).route('/users').get(handler);
app.enable('etag').get('/enabled', handler);
app.disable('etag').get('/disabled', handler);
app.engine('pug', handler).get('/engine', handler);
app.param('id', handler).get('/param', handler);
app.all('/all', handler).get('/after-all', handler);
router.use(express.json()).route('/router').post(handler);

app.set('store').get('/setting', handler);
app.get('store').route('/getter').get(handler);
app.listen(3000).get('/server', handler);
