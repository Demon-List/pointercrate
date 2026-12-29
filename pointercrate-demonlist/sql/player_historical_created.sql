SELECT demons.id, demons.name, demons.position, demons.rated_position
FROM demons
INNER JOIN creators ON demons.id = creators.demon
LEFT JOIN demon_additions ON demon_additions.id = demons.id
WHERE creators.creator = $1 AND (COALESCE(
    (SELECT MAX(time) FROM creator_additions WHERE creator_additions.demon = creators.demon AND creator_additions.creator = creators.creator),
    demon_additions.time
) >= $2) IS NOT TRUE
