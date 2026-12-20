//! Filter local metadata before pagination, leaving full paths, page data and
//! thumbnail decoding to the visible rows only.
use super::{Card, Link, Media, Page, Query, SIZE};
use std::{cmp::Ordering, collections::BTreeMap, path::PathBuf};

fn name_order(left: &[u16], right: &[u16]) -> Ordering {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CompareStringEx(
            locale: *const u16,
            flags: u32,
            left: *const u16,
            len: i32,
            right: *const u16,
            size: i32,
            version: *const (),
            reserved: *const (),
            sort: isize,
        ) -> i32;
    }
    if left.is_empty() || right.is_empty() {
        return left.cmp(right);
    }
    // ko-KR
    const KO: [u16; 6] = [107, 111, 45, 75, 82, 0];
    // NORM_IGNORECASE | NORM_IGNORENONSPACE | SORT_DIGITSASNUMBERS
    // SAFETY: the locale is terminated, input lengths are UTF-16 code units
    // and no buffer is mutated or retained across this synchronous call.
    match unsafe {
        CompareStringEx(
            KO.as_ptr(),
            0x0b,
            left.as_ptr(),
            left.len() as i32,
            right.as_ptr(),
            right.len() as i32,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    } {
        1 => Ordering::Less,
        2 => Ordering::Equal,
        3 => Ordering::Greater,
        _ => left.cmp(right),
    }
}

fn first_folder(path: &str) -> Option<&str> {
    let mut parts = path.split(['/', '\\']);
    let folder = parts.next()?;
    (!folder.is_empty() && !matches!(folder, "." | "..") && !folder.contains(':')).then_some(folder)
}

fn search(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(super) fn list(
    db: &rusqlite::Connection,
    q: &Query,
    page: u32,
    root: Option<PathBuf>,
) -> rusqlite::Result<Page> {
    let mut dirs = BTreeMap::new();
    if let Some(files) = root.as_ref().and_then(|dir| dir.read_dir().ok()) {
        for entry in files.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name != ".lakomics-thumbs" {
                    dirs.insert(name, 0);
                }
            }
        }
    }
    let terms = q.text.split_whitespace().map(search).collect::<Vec<_>>();
    let mut stmt=db.prepare("SELECT id,title,coalesce(author,''),page_count,relative_path FROM manga_series ORDER BY modified_at DESC,id")?;
    let mut rows = stmt.query([])?;
    let mut all = 0;
    let mut matched = Vec::new();
    while let Some(r) = rows.next()? {
        let relative: String = r.get(4)?;
        let folder = first_folder(&relative);
        all += 1;
        if let Some(n) = folder.and_then(|f| dirs.get_mut(f)) {
            *n += 1;
        }
        if !q.filter.is_empty() && folder != Some(&q.filter) {
            continue;
        }
        let title: String = r.get(1)?;
        let author: String = r.get(2)?;
        if !terms.is_empty() {
            let names = search(&format!("{title} {author}"));
            let initials = crate::find::initials(&names);
            if !terms
                .iter()
                .all(|term| names.contains(term) || initials.contains(term))
            {
                continue;
            }
        }
        let key = match q.sort {
            1 => &title[..],
            2 => &author[..],
            _ => "",
        };
        matched.push((
            r.get::<_, String>(0)?,
            key.encode_utf16().collect::<Vec<_>>(),
            r.get::<_, i32>(3)?,
        ));
    }
    match q.sort {
        1 | 2 => matched.sort_by(|a, b| name_order(&a.1, &b.1)),
        3 => matched.sort_by_key(|item| std::cmp::Reverse(item.2)),
        _ => {}
    }
    let total = matched.len() as u64;
    let mut details=db.prepare("SELECT title,coalesce(author,''),relative_path,thumbnail_relative_path,coalesce(cast(modified_at as text),''),gallery_id FROM manga_series WHERE id=?1")?;
    let mut cards = Vec::new();
    for (id, _, pages) in matched.into_iter().skip(page as usize * SIZE).take(SIZE) {
        cards.push(details.query_row([&id], |r| {
            Ok(Card {
                group: String::new(),
                versions: 1,
                saved_other: false,
                title: r.get(0)?,
                subtitle: r.get(1)?,
                pages,
                meta: format!("로컬 · {pages}쪽"),
                marked: false,
                language: String::new(),
                media: Media::Local {
                    root: root.clone(),
                    folder: r.get(2)?,
                    thumbnail: r.get(3)?,
                    revision: r.get(4)?,
                    id: id.clone(),
                    gallery: r
                        .get::<_, Option<String>>(5)?
                        .and_then(|v| v.parse::<u64>().ok())
                        .filter(|n| *n > 0),
                },
            })
        })?);
    }
    let mut folders = vec![Link {
        label: "전체".into(),
        count: all,
        ..Default::default()
    }];
    for (name, count) in dirs {
        folders.push(Link {
            filter: name.clone(),
            label: name,
            count,
            ..Default::default()
        });
    }
    Ok(Page {
        cards,
        total: Some(total),
        folders,
    })
}
