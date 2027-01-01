import express from 'express';
const app = express();
app.head('/health', (_req, res) => res.end());
