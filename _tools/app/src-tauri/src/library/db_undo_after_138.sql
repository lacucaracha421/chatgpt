-- Test fixtures only. Remove later schema objects before replaying migrations.
DROP TABLE IF EXISTS character_background;
DROP TABLE IF EXISTS character_broad_folder_fallbacks;
DROP TABLE IF EXISTS asset_routing_state;
DROP TRIGGER IF EXISTS character_shadow_invalidate;
DROP TABLE IF EXISTS character_shadow_jobs;
DROP INDEX IF EXISTS auto_jobs_similarity_pending;
DROP INDEX IF EXISTS auto_jobs_similarity_failed;
DROP INDEX IF EXISTS auto_jobs_trash_expired;
DROP INDEX IF EXISTS auto_jobs_spine_status;
DROP TABLE IF EXISTS manga_scan_publications;
DROP TABLE IF EXISTS manga_spine_scans;
