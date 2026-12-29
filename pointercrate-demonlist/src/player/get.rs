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
            let score = sqlx::query_file_scalar!("sql/player_historical_score.sql", list, id, time)
                .fetch_optional(&mut *connection)
                .await?
                .flatten()
                .filter(|_| !self.player.base.banned);

            if list {
                self.player.rated_score = score;
            } else {
                self.player.score = score;
            }
        }

        self.records = sqlx::query_file!("sql/player_historical_records.sql", id, time)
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

        self.verified = sqlx::query_file_as!(MinimalDemon, "sql/player_historical_verified.sql", id, time)
            .fetch_all(&mut *connection)
            .await?;

        self.published = sqlx::query_file_as!(MinimalDemon, "sql/player_historical_published.sql", id, time)
            .fetch_all(&mut *connection)
            .await?;

        self.created = sqlx::query_file_as!(MinimalDemon, "sql/player_historical_created.sql", id, time)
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

        let positions: HashMap<i32, (i16, Option<i16>)> = sqlx::query_file!("sql/player_historical_demon_positions.sql", &ids, time)
            .fetch_all(connection)
            .await?
            .into_iter()
            .map(|row| (row.id, (row.position, row.rated_position)))
            .collect();

        for demon in self
            .records
            .iter_mut()
            .map(|record| &mut record.demon)
            .chain(self.verified.iter_mut())
            .chain(self.published.iter_mut())
            .chain(self.created.iter_mut())
        {
            if let Some(&(position, rated_position)) = positions.get(&demon.id) {
                demon.position = position;
                demon.rated_position = rated_position;
            }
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
