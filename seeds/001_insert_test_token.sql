INSERT INTO token (value, is_active, expires_at)
VALUES ('testtoken123', true, now() + interval '30 days')
ON CONFLICT (value) DO NOTHING;
