SELECT score
FROM player_score_log
WHERE list = $1 AND player = $2 AND time < $3
ORDER BY time DESC
LIMIT 1
