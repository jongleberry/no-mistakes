import express from 'express';

const app = express();
const users = app.use(express.json()).route('/users');
users.get((_req, res) => res.json([]));
