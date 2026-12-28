DROP INDEX demon_modifications_rated_idx;
DROP INDEX demon_modifications_id_time_idx;
DROP TRIGGER player_merge_trigger ON players;
DROP FUNCTION merge_player_score_logs();
DROP TRIGGER player_score_change_trigger ON players;
DROP FUNCTION log_player_score_change();
DROP TABLE player_score_log;
