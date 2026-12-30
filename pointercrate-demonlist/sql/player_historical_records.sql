WITH player_ids AS (
    SELECT $1::INT AS id
    UNION
    SELECT record_modifications.player
    FROM record_modifications
    INNER JOIN records ON records.id = record_modifications.id
    INNER JOIN player_deletions ON player_deletions.id = record_modifications.player AND player_deletions.time = record_modifications.time
    WHERE records.player = $1
)
SELECT DISTINCT ON (demons.id)
    old.id AS "id!",
    old.progress AS "progress!",
    CASE WHEN players.link_banned OR old.deleted THEN NULL ELSE old.video::text END AS video,
    demons.id AS demon_id,
    demons.name,
    demons.position,
    demons.rated_position
FROM (
    SELECT
        ids.id,
        records.id IS NULL AS deleted,
        COALESCE((SELECT player FROM record_modifications WHERE id = ids.id AND time >= $2 AND player IS NOT NULL ORDER BY time, audit_id LIMIT 1), records.player) AS player,
        COALESCE((SELECT demon FROM record_modifications WHERE id = ids.id AND time >= $2 AND demon IS NOT NULL ORDER BY time, audit_id LIMIT 1), records.demon) AS demon,
        COALESCE((SELECT status_ FROM record_modifications WHERE id = ids.id AND time >= $2 AND status_ IS NOT NULL ORDER BY time, audit_id LIMIT 1), records.status_) AS status_,
        COALESCE((SELECT progress FROM record_modifications WHERE id = ids.id AND time >= $2 AND progress IS NOT NULL ORDER BY time, audit_id LIMIT 1), records.progress) AS progress,
        COALESCE((SELECT video FROM record_modifications WHERE id = ids.id AND time >= $2 AND video IS NOT NULL ORDER BY time, audit_id LIMIT 1), records.video) AS video
    FROM (
        SELECT id FROM records WHERE player IN (SELECT id FROM player_ids)
        UNION
        SELECT id FROM record_modifications WHERE player IN (SELECT id FROM player_ids)
    ) ids
    LEFT JOIN records ON records.id = ids.id
    LEFT JOIN record_additions ON record_additions.id = ids.id
    WHERE (record_additions.time IS NULL OR record_additions.time < $2)
) old
INNER JOIN demons ON demons.id = old.demon
INNER JOIN players ON players.id = $1
LEFT JOIN demon_additions ON demon_additions.id = demons.id
WHERE old.player IN (SELECT id FROM player_ids) AND old.status_ = 'APPROVED'
    AND (demon_additions.time IS NULL OR demon_additions.time < $2)
ORDER BY demons.id, old.progress DESC
