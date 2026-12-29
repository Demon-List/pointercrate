CREATE TABLE player_score_log (
    list BOOLEAN NOT NULL, -- 0 = rated+, 1 = demonlist
    time TIMESTAMP WITHOUT TIME ZONE DEFAULT (NOW() AT TIME ZONE 'utc') NOT NULL,
    player INT NOT NULL,
    score FLOAT
);
-- backfill using https://github.com/Demon-List/player-score-logs

CREATE INDEX player_score_log_list_player_time_idx ON player_score_log (list, player, time DESC) INCLUDE (score);

CREATE FUNCTION log_player_score_change() RETURNS trigger AS $log_player_score_change$
BEGIN
    IF NEW.score IS DISTINCT FROM OLD.score THEN
        DELETE FROM player_score_log WHERE list = TRUE AND player = NEW.id AND time = (NOW() AT TIME ZONE 'utc');
        INSERT INTO player_score_log (list, player, score) VALUES (TRUE, NEW.id, NEW.score);
    END IF;

    IF NEW.ratedplus_score IS DISTINCT FROM OLD.ratedplus_score THEN
        DELETE FROM player_score_log WHERE list = FALSE AND player = NEW.id AND time = (NOW() AT TIME ZONE 'utc');
        INSERT INTO player_score_log (list, player, score) VALUES (FALSE, NEW.id, NEW.ratedplus_score);
    END IF;

    RETURN NULL;
END;
$log_player_score_change$ LANGUAGE plpgsql;

CREATE TRIGGER player_score_change_trigger AFTER UPDATE ON players FOR EACH ROW EXECUTE PROCEDURE log_player_score_change();

CREATE FUNCTION merge_player_score_logs() RETURNS trigger AS $merge_player_score_logs$
BEGIN
    IF NEW.name IS DISTINCT FROM OLD.name THEN
        UPDATE player_score_log SET player = NEW.id
        WHERE player IN (SELECT id FROM player_modifications WHERE id <> NEW.id AND name = NEW.name AND time = (NOW() AT TIME ZONE 'utc'));
    END IF;

    RETURN NULL;
END;
$merge_player_score_logs$ LANGUAGE plpgsql;

CREATE TRIGGER player_merge_trigger AFTER UPDATE ON players FOR EACH ROW EXECUTE PROCEDURE merge_player_score_logs();

CREATE INDEX demon_modifications_id_time_idx ON demon_modifications (id, time, audit_id);
CREATE INDEX demon_modifications_rated_idx ON demon_modifications (id, time, audit_id) WHERE rated IS NOT NULL;
CREATE INDEX demon_modifications_verifier_idx ON demon_modifications (id, time, audit_id) WHERE verifier IS NOT NULL;


CREATE INDEX records_player_idx ON records (player);
CREATE INDEX record_modifications_player_idx ON record_modifications (player) WHERE player IS NOT NULL;
CREATE INDEX record_modifications_id_time_idx ON record_modifications (id, time, audit_id);
CREATE INDEX record_additions_id_idx ON record_additions (id);
