const axios = require("axios");
let api = new Map();
module.exports = { api };
api = axios.create();
