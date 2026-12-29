WITH player_ids AS (
    SELECT $1::INT AS id
    UNION
    SELECT record_modifications.player
    FROM record_modifications
    INNER JOIN records ON records.id = record_modifications.id
    INNER JOIN player_deletions ON player_deletions.id = record_modifications.player AND player_deletions.time = record_modifications.time
    WHERE records.player = $1
)
SELECT demons.id AS "id!", name AS "name!", position AS "position!", rated_position
FROM demons
LEFT JOIN demon_additions ON demon_additions.id = demons.id
WHERE COALESCE((SELECT verifier FROM demon_modifications WHERE id = demons.id AND time >= $2 AND verifier IS NOT NULL ORDER BY time, audit_id LIMIT 1), demons.verifier) IN (SELECT id FROM player_ids)
    AND (demon_additions.time IS NULL OR demon_additions.time < $2)
