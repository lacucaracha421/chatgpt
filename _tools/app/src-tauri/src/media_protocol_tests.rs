    use tauri::http::{
        header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE},
        Response, StatusCode,
    };

    use super::{cached_preview_from, PreviewCache, PreviewCacheKey, PreviewVariant};

    fn preview_test_response(status: StatusCode, bytes: &[u8]) -> Response<Vec<u8>> {
        Response::builder()
            .status(status)
            .header(CONTENT_TYPE, "image/png")
            .body(bytes.to_vec())
            .unwrap()
    }

    #[test]
    fn preview_cache_hit_returns_stored_bytes_without_fetching() {
        let cache = std::sync::Mutex::new(PreviewCache::new(32));
        let key = PreviewCacheKey::new(PreviewVariant::IgdbCover, "cover-1");
        let mut fetches = 0;

        cached_preview_from(&cache, key.clone(), || {
            fetches += 1;
            preview_test_response(StatusCode::OK, b"cached")
        });
        let response = cached_preview_from(&cache, key, || {
            fetches += 1;
            preview_test_response(StatusCode::OK, b"fresh")
        });

        assert_eq!(fetches, 1);
        assert_eq!(response.body(), b"cached");
        assert_eq!(response.headers()[CONTENT_TYPE], "image/png");
        assert_eq!(response.headers()[CACHE_CONTROL], "private, max-age=86400");
        assert_eq!(response.headers()[CONTENT_LENGTH], "6");
    }

    #[test]
    fn preview_cache_does_not_store_errors() {
        let cache = std::sync::Mutex::new(PreviewCache::new(32));
        let key = PreviewCacheKey::new(PreviewVariant::TmdbPoster, "poster-1");
        let mut fetches = 0;

        for _ in 0..2 {
            let response = cached_preview_from(&cache, key.clone(), || {
                fetches += 1;
                preview_test_response(StatusCode::NOT_FOUND, b"")
            });
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
        }

        assert_eq!(fetches, 2);
    }

    #[test]
    fn preview_cache_evicts_the_oldest_entry_over_budget() {
        let cache = std::sync::Mutex::new(PreviewCache::new(5));
        let oldest = PreviewCacheKey::new(PreviewVariant::IgdbCover, "oldest");
        let newest = PreviewCacheKey::new(PreviewVariant::TmdbPoster, "newest");

        cached_preview_from(&cache, oldest.clone(), || {
            preview_test_response(StatusCode::OK, b"123")
        });
        cached_preview_from(&cache, newest.clone(), || {
            preview_test_response(StatusCode::OK, b"456")
        });

        let newest_response = cached_preview_from(&cache, newest, || {
            panic!("the newest entry should remain cached")
        });
        assert_eq!(newest_response.body(), b"456");

        let mut refetched = 0;
        let oldest_response = cached_preview_from(&cache, oldest, || {
            refetched += 1;
            preview_test_response(StatusCode::OK, b"789")
        });
        assert_eq!(refetched, 1);
        assert_eq!(oldest_response.body(), b"789");
    }
