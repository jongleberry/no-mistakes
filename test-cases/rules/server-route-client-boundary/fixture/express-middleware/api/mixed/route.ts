import axios from 'axios';
import express from 'express';

const app = express();
app['use'](express.json()).get('/users', (_req, res) => res.json([]));
axios.post('/audit');
