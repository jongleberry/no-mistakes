import express from 'express';

declare const method: string;
const app = express();
app[method](express.json()).get('/users', (_req, res) => res.json([]));
