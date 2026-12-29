SELECT list.id AS "id!", list.position_ AS "position!", rated_list.position_ AS rated_position
FROM list_at(FALSE, $2) list
LEFT JOIN list_at(TRUE, $2) rated_list ON rated_list.id = list.id
WHERE list.id = ANY($1)
