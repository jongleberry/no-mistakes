const axios = require("axios");
let api = new Map();
exports.api = api;
api = axios.create();
