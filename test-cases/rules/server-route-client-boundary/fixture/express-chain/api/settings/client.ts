import axios from 'axios';

export const settings = () => axios.get('/settings');
