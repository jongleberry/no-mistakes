declare const app: any;
const handler = () => true;
app.set('view engine', 'pug').get('/unrelated', handler);
app.use(handler).route('/unrelated').get(handler);
