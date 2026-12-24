use std::io::Read;

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::error::LibraryError;

const MAX_GALLERY_HTML_BYTES: usize = 5 * 1024 * 1024;

/// 원본 갤러리 매니페스트에 기록하는 provider 태그. 매니페스트 캐시 경로명과
/// 검증 모두 이 값 하나로 결정된다.
pub(crate) const REMOTE_GALLERY_PROVIDER: &str = super::catalog_provider::LEGACY_VCK_PROVIDER;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemotePageDescriptor {
    pub(crate) url: String,
    pub(crate) name: Option<String>,
    pub(crate) width: Option<u32>,
    pub(crate) height: Option<u32>,
    pub(crate) expires_at: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemoteGalleryManifest {
    pub(crate) provider: String,
    pub(crate) work_id: String,
    pub(crate) pages: Vec<RemotePageDescriptor>,
}

#[derive(Deserialize)]
struct GalleryPayload {
    files: Vec<GalleryFile>,
}

#[derive(Deserialize)]
struct GalleryFile {
    name: Option<String>,
    image: Option<GalleryImage>,
}

#[derive(Deserialize)]
struct GalleryImage {
    url: String,
    width: Option<u32>,
    height: Option<u32>,
}

pub(crate) fn parse_khentai_gallery(html: &str) -> Result<Vec<RemotePageDescriptor>, LibraryError> {
    let pattern = Regex::new(r"(?is)const\s+gallery\s*=\s*(\{.*?\});\s*</script>")
        .expect("static gallery pattern is valid");
    let json = pattern
        .captures(html)
        .and_then(|captures| captures.get(1))
        .ok_or(LibraryError::InvalidRemoteGallery)?
        .as_str();
    let gallery: GalleryPayload =
        serde_json::from_str(json).map_err(|_| LibraryError::InvalidRemoteGallery)?;
    let mut pages = Vec::with_capacity(gallery.files.len());
    for file in gallery.files {
        let Some(image) = file.image else {
            continue;
        };
        let url = url::Url::parse(&image.url).map_err(|_| LibraryError::InvalidRemoteGallery)?;
        if url.scheme() != "https"
            || !url
                .host_str()
                .is_some_and(|host| host == "siam-cdn.net" || host.ends_with(".siam-cdn.net"))
        {
            return Err(LibraryError::InvalidRemoteGallery);
        }
        let expires_at = url
            .query_pairs()
            .find_map(|(key, value)| (key == "expires").then(|| value.parse().ok()).flatten());
        pages.push(RemotePageDescriptor {
            url: image.url,
            name: file.name.filter(|name| name.len() <= 1_000),
            width: image.width,
            height: image.height,
            expires_at,
        });
    }
    if pages.is_empty() {
        return Err(LibraryError::InvalidRemoteGallery);
    }
    Ok(pages)
}

/// k-hentai에 (PC가) 직접 닿는 레거시 경로. WebView2 carrier에서만 쓴다.
/// VPS carrier는 이 함수를 우회한다 — 한국 네트워크에 의존하지 않기 위함.
pub(crate) fn fetch_gallery_html_direct(work_id: u64) -> Result<String, LibraryError> {
    let mut response = crate::catalog_source::gallery_agent()
        .get(format!("https://k-hentai.org/r/{work_id}"))
        .header(
            "User-Agent",
            format!("Lakomics/{}", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|_| LibraryError::RemoteGalleryUnavailable)?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take((MAX_GALLERY_HTML_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| LibraryError::RemoteGalleryUnavailable)?;
    if bytes.len() > MAX_GALLERY_HTML_BYTES {
        return Err(LibraryError::InvalidRemoteGallery);
    }
    String::from_utf8(bytes).map_err(|_| LibraryError::InvalidRemoteGallery)
}

/// 갤러리 HTML을 운영 전송원에서 가져온다. `source`는 k-hentai 직접 전송
/// (WebView2/직접 ureq)이거나 일본 VPS 프록시다. 응답 본문 형식은 양쪽 동일.
pub(crate) fn fetch_khentai_gallery(
    work_id: u64,
    source: &dyn crate::catalog_source::CatalogSource,
) -> Result<Vec<RemotePageDescriptor>, LibraryError> {
    let html = source.fetch_gallery(work_id)?;
    parse_khentai_gallery(&html)
}


#[cfg(test)]
mod tests {
    use super::parse_khentai_gallery;

    const HTML: &str = r#"
      <html><script>
        const gallery = {"files":[
          {"name":"001.webp","image":{"url":"https://a.siam-cdn.net/1.webp?expires=1800000100","width":1200,"height":1800}},
          {"name":"002.webp","image":{"url":"https://a.siam-cdn.net/2.webp?expires=1800000000","width":1200,"height":1800}}
        ]};
      </script></html>
    "#;

    #[test]
    fn parses_signed_khentai_pages_and_earliest_expiry() {
        let pages = parse_khentai_gallery(HTML).unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].name.as_deref(), Some("001.webp"));
        assert_eq!(pages[0].width, Some(1200));
        assert_eq!(pages[1].expires_at, Some(1_800_000_000));
    }

    #[test]
    fn rejects_missing_or_empty_gallery_data() {
        assert!(parse_khentai_gallery("<html>404</html>").is_err());
        assert!(
            parse_khentai_gallery(r#"<script>const gallery = {"files":[]};</script>"#).is_err()
        );
    }
}
