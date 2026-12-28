SELECT index, rank, id, name, banned, score, subdivision, iso_country_code, nation
FROM (
    SELECT
        RANK() OVER (ORDER BY log.score DESC NULLS LAST, log.player) AS index,
        CASE WHEN log.score > 0 THEN RANK() OVER (ORDER BY log.score DESC NULLS LAST) END AS rank,
        log.player AS id,
        CASE WHEN players.banned THEN '-' ELSE COALESCE(players.name, '-') END AS name,
        COALESCE(players.banned, TRUE) AS banned,
        log.score,
        CASE WHEN NOT players.banned THEN players.subdivision END AS subdivision,
        nationalities.iso_country_code,
        nationalities.nation,
        nationalities.continent
    FROM (
        SELECT DISTINCT ON (player) player, score
        FROM player_score_log
        WHERE list = $9 AND time < $10
        ORDER BY player, time DESC
    ) log
    LEFT OUTER JOIN players ON players.id = log.player
    LEFT OUTER JOIN nationalities ON players.nationality = nationalities.iso_country_code AND NOT players.banned
    WHERE $11 OR log.player NOT IN (SELECT id FROM players WHERE banned)
) p
WHERE score IS NOT NULL
  AND (index < $1 OR $1 IS NULL)
  AND (index > $2 OR $2 IS NULL)
  AND (STRPOS(name, $3::CITEXT) > 0 OR $3 is NULL)
  AND (nation = $4 OR iso_country_code = $4 OR (nation IS NULL AND $5) OR ($4 IS NULL AND NOT $5))
  AND (continent = CAST($6::TEXT AS continent) OR $6 IS NULL)
  AND (subdivision = $7 OR $7 IS NULL)
ORDER BY index {}
LIMIT $8
