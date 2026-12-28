import express from 'express'

const app = express()
const router = express.Router()
const h = (req, res) => res.end()
function addBirds(router) { router.get('/birds', h) }
addBirds(router)
function mount(app) { app.use('/api', router) }
mount(app)
const saved = app.route('/saved')
function attach(saved) { saved.get(h) }
attach(saved)
