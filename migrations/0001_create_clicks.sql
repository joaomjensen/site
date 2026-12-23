-- Migration number: 0001 	 2026-12-23T17:16:50.921Z
CREATE TABLE clicks (
  id INTEGER PRIMARY KEY,
  link TEXT NOT NULL,
  visitor_id TEXT NOT NULL,
  country TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX idx_clicks_link ON clicks (link);
CREATE INDEX idx_clicks_created_at ON clicks (created_at);