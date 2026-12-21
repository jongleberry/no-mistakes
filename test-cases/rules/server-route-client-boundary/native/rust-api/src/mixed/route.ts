import express from 'express';

const app = express();
app.get('/api/mixed', (_req, res) => res.json({}));
