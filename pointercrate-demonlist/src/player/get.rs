use crate::{
    creator::created_by,
    demon::{published_by, verified_by, MinimalDemon},
    error::{DemonlistError, Result},
    nationality::{Nationality, Subdivision},
    player::{DatabasePlayer, FullPlayer, Player},
    record::{approved_records_by, MinimalRecordD, RecordStatus},
};
use chrono::{DateTime, Utc};
use sqlx::{Error, PgConnection};
use std::collections::HashMap;

impl Player {
    pub async fn upgrade(self, connection: &mut PgConnection) -> Result<FullPlayer> {
        let records = approved_records_by(&self.base, connection).await?;
        let published = published_by(&self.base, connection).await?;
        let verified = verified_by(&self.base, connection).await?;
        let created = created_by(self.base.id, connection).await?;

        Ok(FullPlayer {
            player: self,
            records,
            created,
            verified,
            published,
        })
    }

    pub async fn by_id(id: i32, connection: &mut PgConnection) -> Result<Player> {
        let result = sqlx::query!(
            r#"SELECT players.id, players.name, banned, players.score, players.ratedplus_score, nationalities.nation::text, iso_country_code::text, iso_code::text as subdivision_code, subdivisions.name::text as subdivision_name, player_ranks.rank, player_ranks.ratedplus_rank FROM players LEFT OUTER JOIN nationalities ON 
             players.nationality = nationalities.iso_country_code LEFT OUTER JOIN subdivisions ON players.subdivision = subdivisions.iso_code LEFT OUTER JOIN player_ranks ON player_ranks.id = players.id WHERE players.id = $1 AND (subdivisions.nation=nationalities.iso_country_code or players.subdivision is null)"#,
            id
        )
        .fetch_one(connection)
        .await;

        match result {
            Ok(row) => {
                let nationality = if let (Some(nation), Some(iso_country_code)) = (row.nation, row.iso_country_code) {
                    Some(Nationality {
                        iso_country_code,
                        nation,
                        subdivision: if let (Some(subdivision), Some(subdivision_code)) = (row.subdivision_name, row.subdivision_code) {
                            Some(Subdivision {
                                iso_code: subdivision_code,
                                name: subdivision,
                            })
                        } else {
                            None
                        },
                    })
                } else {
                    None
                };
                Ok(Player {
                    base: DatabasePlayer {
                        id: row.id,
                        name: row.name,
                        banned: row.banned,
                    },
                    rated_score: row.score,
                    score: row.ratedplus_score,
                    rated_rank: row.rank,
                    rank: row.ratedplus_rank,
                    nationality,
                })
            },
            Err(Error::RowNotFound) => Err(DemonlistError::PlayerNotFound { player_id: id }),
            Err(err) => Err(err.into()),
        }
    }
}

impl FullPlayer {
    pub async fn time_shift(&mut self, time: &DateTime<Utc>, connection: &mut PgConnection) -> Result<()> {
        let id = self.player.base.id;
        let time = time.naive_utc();

        // in the player score log, true/false represents demonlist/r+list
        for list in [true, false] {
            let score = sqlx::query_scalar!(
                "SELECT score FROM player_score_log WHERE list = $1 AND player = $2 AND time < $3 ORDER BY time DESC LIMIT 1",
                list,
                id,
                time
            )
            .fetch_optional(&mut *connection)
            .await?
            .flatten()
            .filter(|_| !self.player.base.banned);

            let rank = match score {
                Some(score) if score > 0.0 => {
                    sqlx::query_scalar!(
                        r#"SELECT COUNT(*) + 1
                        FROM (
                            SELECT DISTINCT ON (player) player, score
                            FROM player_score_log
                            WHERE list = $1 AND time < $2
                            ORDER BY player, time DESC
                        ) log
                        WHERE score > $3 AND player NOT IN (SELECT id FROM players WHERE banned)"#,
                        list,
                        time,
                        score
                    )
                    .fetch_one(&mut *connection)
                    .await?
                },
                _ => None,
            };

            if list {
                self.player.rated_score = score;
                self.player.rated_rank = rank;
            } else {
                self.player.score = score;
                self.player.rank = rank;
            }
        }

        self.records = sqlx::query!(
            r#"SELECT records.id, progress, CASE WHEN players.link_banned THEN NULL ELSE records.video::text END, demons.id AS demon_id,
             demons.name, demons.position, demons.rated_position FROM records INNER JOIN demons ON records.demon = demons.id INNER JOIN players ON players.id
             = $1 WHERE status_ = 'APPROVED' AND records.player = $1 AND records.date < $2"#,
            id,
            time
        )
        .fetch_all(&mut *connection)
        .await?
        .into_iter()
        .map(|row| MinimalRecordD {
            id: row.id,
            progress: row.progress,
            video: row.video,
            status: RecordStatus::Approved,
            demon: MinimalDemon {
                id: row.demon_id,
                position: row.position,
                rated_position: row.rated_position,
                name: row.name,
            },
        })
        .collect();

        self.verified = sqlx::query_as!(
            MinimalDemon,
            r#"SELECT demons.id, name, position, rated_position FROM demons LEFT JOIN demon_additions ON demon_additions.id = demons.id
             WHERE verifier = $1 AND COALESCE(demon_additions.time, '-infinity') < $2"#,
            id,
            time
        )
        .fetch_all(&mut *connection)
        .await?;

        self.published = sqlx::query_as!(
            MinimalDemon,
            r#"SELECT demons.id, name, position, rated_position FROM demons LEFT JOIN demon_additions ON demon_additions.id = demons.id
             WHERE publisher = $1 AND COALESCE(demon_additions.time, '-infinity') < $2"#,
            id,
            time
        )
        .fetch_all(&mut *connection)
        .await?;

        self.created = sqlx::query_as!(
            MinimalDemon,
            r#"SELECT demons.id, demons.name, demons.position, demons.rated_position FROM demons INNER JOIN creators ON demons.id = creators.demon
             LEFT JOIN demon_additions ON demon_additions.id = demons.id
             WHERE creators.creator = $1 AND COALESCE(
                (SELECT MAX(time) FROM creator_additions WHERE creator_additions.demon = creators.demon AND creator_additions.creator = creators.creator),
                demon_additions.time,
                '-infinity'
             ) < $2"#,
            id,
            time
        )
        .fetch_all(&mut *connection)
        .await?;

        let ids: Vec<i32> = self
            .records
            .iter()
            .map(|record| record.demon.id)
            .chain(self.verified.iter().map(|demon| demon.id))
            .chain(self.published.iter().map(|demon| demon.id))
            .chain(self.created.iter().map(|demon| demon.id))
            .collect();

        let positions: HashMap<i32, (Option<i16>, Option<i16>, Option<bool>)> = sqlx::query!(
            r#"SELECT ids.id AS "id!",
                (SELECT position FROM demon_modifications WHERE id = ids.id AND time >= $2 AND position != -1 ORDER BY time, audit_id LIMIT 1),
                (SELECT rated_position FROM demon_modifications WHERE id = ids.id AND time >= $2 AND rated_position IS NOT NULL ORDER BY time, audit_id LIMIT 1),
                (SELECT rated FROM demon_modifications WHERE id = ids.id AND time >= $2 AND rated IS NOT NULL ORDER BY time, audit_id LIMIT 1)
             FROM UNNEST($1::INT[]) AS ids(id)"#,
            &ids,
            time
        )
        .fetch_all(connection)
        .await?
        .into_iter()
        .map(|row| (row.id, (row.position, row.rated_position, row.rated)))
        .collect();

        for demon in self
            .records
            .iter_mut()
            .map(|record| &mut record.demon)
            .chain(self.verified.iter_mut())
            .chain(self.published.iter_mut())
            .chain(self.created.iter_mut())
        {
            let (position, rated_position, rated) = positions.get(&demon.id).copied().unwrap_or_default();

            demon.position = position.unwrap_or(demon.position);
            demon.rated_position = match rated.unwrap_or(demon.rated_position.is_some()) {
                true => rated_position.or(demon.rated_position),
                false => None,
            };
        }

        Ok(())
    }
}

impl DatabasePlayer {
    pub async fn by_name(name: &str, connection: &mut PgConnection) -> Result<DatabasePlayer> {
        let name = name.trim();

        let result = sqlx::query_as!(DatabasePlayer, "SELECT id, name, banned FROM players WHERE name = $1::CITEXT", name)
            .fetch_one(connection)
            .await;

        match result {
            Ok(player) => Ok(player),
            Err(Error::RowNotFound) => Err(DemonlistError::PlayerNotFoundName {
                player_name: name.to_string(),
            }),
            Err(err) => Err(err.into()),
        }
    }

    pub async fn by_id(id: i32, connection: &mut PgConnection) -> Result<DatabasePlayer> {
        let result = sqlx::query_as!(DatabasePlayer, r#"SELECT id, name, banned FROM players WHERE id = $1"#, id)
            .fetch_one(connection)
            .await;

        match result {
            Ok(player) => Ok(player),
            Err(Error::RowNotFound) => Err(DemonlistError::PlayerNotFound { player_id: id }),
            Err(err) => Err(err.into()),
        }
    }

    pub async fn by_name_or_create(name: &str, connection: &mut PgConnection) -> Result<DatabasePlayer> {
        match Self::by_name(name, connection).await {
            Err(DemonlistError::PlayerNotFoundName { player_name }) => {
                let id = sqlx::query!("INSERT INTO players (name) VALUES ($1) RETURNING id", player_name)
                    .fetch_one(connection)
                    .await?
                    .id;

                Ok(DatabasePlayer {
                    id,
                    name: player_name,
                    banned: false,
                })
            },
            result => result,
        }
    }
}

#[cfg(test)]
mod tests {
    use sqlx::{pool::PoolConnection, Postgres};

    use crate::{error::DemonlistError, player::DatabasePlayer};

    #[sqlx::test(migrations = "../migrations")]
    async fn test_by_name_or_create(mut conn: PoolConnection<Postgres>) {
        // No players: return error
        assert_eq!(
            DatabasePlayer::by_name("PlasmaLust", &mut conn).await,
            Err(DemonlistError::PlayerNotFoundName {
                player_name: "PlasmaLust".to_string()
            })
        );

        // White spaces are trimmed, even in the error case
        assert_eq!(
            DatabasePlayer::by_name(" PlasmaLust ", &mut conn).await,
            Err(DemonlistError::PlayerNotFoundName {
                player_name: "PlasmaLust".to_string()
            })
        );

        // Create the player
        let player = DatabasePlayer::by_name_or_create(" PlasmaLust", &mut conn).await.unwrap();
        // Whitespaces got stripped
        assert_eq!(player.name, "PlasmaLust");

        // Now `by_name` returns the player
        assert_eq!(DatabasePlayer::by_name("PlasmaLust", &mut conn).await.as_ref(), Ok(&player));
        // Even with whitespaces stripped
        assert_eq!(DatabasePlayer::by_name(" PlasmaLust ", &mut conn).await.as_ref(), Ok(&player));
        // And for different capitalization
        assert_eq!(DatabasePlayer::by_name(" plAsmalust ", &mut conn).await.as_ref(), Ok(&player));

        // Same thing for by_name_or_create
        assert_eq!(
            DatabasePlayer::by_name_or_create("PlasmaLust", &mut conn).await.as_ref(),
            Ok(&player)
        );
        assert_eq!(
            DatabasePlayer::by_name_or_create(" PlasmaLust ", &mut conn).await.as_ref(),
            Ok(&player)
        );
        assert_eq!(
            DatabasePlayer::by_name_or_create(" plAsmalust ", &mut conn).await.as_ref(),
            Ok(&player)
        );
    }
}
