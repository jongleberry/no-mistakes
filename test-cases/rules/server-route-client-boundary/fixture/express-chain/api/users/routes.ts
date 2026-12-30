import express from 'express';

export const app = express();
app.disable('etag').use(express.json()).get('/users', (_req, res) => res.json([]));
app.enable('etag').post('/users', (_req, res) => res.sendStatus(201)).get('/count', (_req, res) => res.json(0));
