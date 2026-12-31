const axios = require("axios");
const api = axios.create();
const store = new Map();
module.exports = { api, store };
