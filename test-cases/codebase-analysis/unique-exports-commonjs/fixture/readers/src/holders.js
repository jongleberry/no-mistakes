const modules = { posts: require('./barrels/posts'), users: require('./barrels/users') };

class Slugs {
  constructor() {
    this.posts = require('./barrels/posts');
    this.users = require('./barrels/users');
  }

  all(text) {
    return [this.posts.viaThis(text), this.users.viaThis(text)];
  }
}

console.log(modules.posts.viaHolder('a'), modules.users.viaHolder('a'), new Slugs().all('a'));
