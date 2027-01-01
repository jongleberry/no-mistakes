const axios = require("axios");
let api = axios.create();
exports.api = api;
api = new Map();
