CREATE TABLE missing_like_modifier (LIKE copy_modifier_source INCLUDING);
CREATE TABLE unknown_like_modifier (LIKE copy_modifier_source EXCLUDING INVENTED);
CREATE TABLE trailing_like_modifier (LIKE copy_modifier_source INCLUDING DEFAULTS closed);
CREATE TABLE empty_like_element (LIKE copy_modifier_source, , second integer);
