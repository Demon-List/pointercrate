SELECT demons.id, name, position, rated_position
FROM demons
LEFT JOIN demon_additions ON demon_additions.id = demons.id
WHERE publisher = $1 AND (demon_additions.time IS NULL OR demon_additions.time < $2)
