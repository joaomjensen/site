-- Migration number: 0002 	 2026-12-25T01:55:31.074Z
ALTER TABLE clicks RENAME TO visits;
ALTER TABLE visits RENAME COLUMN link TO path;
ALTER TABLE visits ADD COLUMN host TEXT NOT NULL DEFAULT 'joaomjensen.com';

-- os registros antigos guardavam só o nome ("github"); agora o path completo
UPDATE visits SET path = '/r/' || path;

DROP INDEX IF EXISTS idx_clicks_link;
DROP INDEX IF EXISTS idx_clicks_created_at;
CREATE INDEX idx_visits_path ON visits(path);
CREATE INDEX idx_visits_created_at ON visits(created_at);