import axios from 'axios';

export async function fetchUsersFromTs() {
  return axios.get('/api/users');
}
