-- The game's own name for what was imported from it, by which another import finds it again.
ALTER TABLE part ADD COLUMN game_id TEXT;
ALTER TABLE machine ADD COLUMN game_id TEXT;
ALTER TABLE recipe ADD COLUMN game_id TEXT;
