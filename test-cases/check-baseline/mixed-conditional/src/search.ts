const term = flag ? 'by name' : 'by ' + 'email';
search.query(term);
const options = flag ? 'by name' : { resource: 'email' };
search.query(options);
