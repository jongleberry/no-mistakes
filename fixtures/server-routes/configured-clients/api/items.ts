import express from 'express'
const app = express()
app.get('/items/:id', (req, res) => res.json({ id: req.params.id }))
app.post('/items/:id', (req, res) => res.sendStatus(204))
