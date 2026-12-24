CREATE TABLE posts (id uuid PRIMARY KEY, title text);
CREATE TABLE orders (id uuid PRIMARY KEY, total integer);
CREATE TABLE drafts (id uuid PRIMARY KEY, title text);
CREATE TABLE notes (id uuid PRIMARY KEY, body text);
CREATE TABLE votes (id uuid PRIMARY KEY, score integer);
