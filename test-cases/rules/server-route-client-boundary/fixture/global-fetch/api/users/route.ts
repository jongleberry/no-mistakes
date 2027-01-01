import express from 'express';

const app = express();
app.get('/users', (_req, res) => res.json([]));
fetch('http://example.test/users');
