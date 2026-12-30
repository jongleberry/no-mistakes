import axios from 'axios';

export const users = () => axios.get('/users');
