CREATE TABLE m (id integer, other integer, a integer[], CONSTRAINT m_key UNIQUE (id));
CREATE TABLE h (id integer, other integer, a integer[], CONSTRAINT h_key UNIQUE (other));
