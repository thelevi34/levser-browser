//! Brave `adblock-rust` integration for Levser Browser.
//!
//! Uses `adblock::Engine` (from https://github.com/brave/adblock-rust) with:
//! - Built-in curated EasyList / EasyPrivacy / Peter Lowe ABP filter rules (`assets/filters.txt`)
//! - Optional user filter lists placed in `<data_dir>/adblock/*.txt`
//! - Fast binary `.dat` engine caching in `<data_dir>/adblock/` for near-instant startup
//! - Zero-lag background initialization so the browser window opens immediately.

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{OnceLock, RwLock};

static BUILTIN_FILTERS: &str = include_str!("../assets/filters.txt");
static ENGINE: OnceLock<RwLock<Engine>> = OnceLock::new();
static RULE_COUNT: AtomicUsize = AtomicUsize::new(0);

fn build_engine(extra_dir: Option<&Path>) -> (Engine, usize) {
    let mut filter_set = FilterSet::new(false);
    let mut count = 0usize;

    let count_lines = |text: &str| {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('!') && !l.starts_with('['))
            .count()
    };
    count += count_lines(BUILTIN_FILTERS);
    filter_set.add_filter_list(BUILTIN_FILTERS.to_string(), ParseOptions::default());

    // Load any additional user-supplied EasyList/EasyPrivacy/uBlock `.txt` lists from `<data_dir>/adblock/`.
    if let Some(dir) = extra_dir {
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
                })
                .collect();
            files.sort();
            for file in files {
                if let Ok(content) = std::fs::read_to_string(&file) {
                    count += count_lines(&content);
                    filter_set.add_filter_list(content, ParseOptions::default());
                }
            }
        }
    }

    (Engine::new_with_filter_set(filter_set), count)
}

fn cache_signature(extra_dir: &Path) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut h = DefaultHasher::new();
    env!("CARGO_PKG_VERSION").hash(&mut h);
    BUILTIN_FILTERS.len().hash(&mut h);
    if let Ok(entries) = std::fs::read_dir(extra_dir) {
        let mut items: Vec<(String, u64, u64)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if !p.is_file()
                    || !p
                        .extension()
                        .and_then(|x| x.to_str())
                        .is_some_and(|x| x.eq_ignore_ascii_case("txt"))
                {
                    return None;
                }
                let meta = e.metadata().ok()?;
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                Some((e.file_name().to_string_lossy().into_owned(), meta.len(), mtime))
            })
            .collect();
        items.sort();
        items.hash(&mut h);
    }
    format!("v1-{:016x}", h.finish())
}

fn load_or_build(data_dir: &Path) -> (Engine, usize) {
    let adblock_dir = data_dir.join("adblock");
    let _ = std::fs::create_dir_all(&adblock_dir);
    let sig = cache_signature(&adblock_dir);
    let dat_path = adblock_dir.join("engine.dat");
    let meta_path = adblock_dir.join("engine.sig");

    if let (Ok(saved_sig), Ok(bytes)) = (std::fs::read_to_string(&meta_path), std::fs::read(&dat_path)) {
        if let Some((s, cnt)) = saved_sig.trim().split_once(':') {
            if s == sig {
                let mut eng = Engine::default();
                if eng.deserialize(&bytes).is_ok() {
                    return (eng, cnt.parse().unwrap_or(0));
                }
            }
        }
    }

    let (eng, count) = build_engine(Some(&adblock_dir));
    let bytes = eng.serialize();
    let tmp = adblock_dir.join("engine.dat.tmp");
    if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, &dat_path).is_ok() {
        let _ = std::fs::write(&meta_path, format!("{sig}:{count}"));
    }
    (eng, count)
}

fn get_engine() -> &'static RwLock<Engine> {
    ENGINE.get_or_init(|| {
        let (eng, count) = build_engine(None);
        RULE_COUNT.store(count, Ordering::Relaxed);
        RwLock::new(eng)
    })
}

/// Warm up the Brave `adblock-rust` engine in the background so window startup stays instant.
pub fn init_async(data_dir: PathBuf) {
    std::thread::spawn(move || {
        let (eng, count) = load_or_build(&data_dir);
        RULE_COUNT.store(count, Ordering::Relaxed);
        if let Some(lock) = ENGINE.get() {
            if let Ok(mut guard) = lock.write() {
                *guard = eng;
            }
        } else {
            let _ = ENGINE.set(RwLock::new(eng));
        }
    });
}

/// Number of active ad/tracker filter rules loaded into the Brave engine.
pub fn rule_count() -> usize {
    let n = RULE_COUNT.load(Ordering::Relaxed);
    if n > 0 {
        n
    } else {
        let _ = get_engine();
        RULE_COUNT.load(Ordering::Relaxed)
    }
}

/// Evaluate a network request with Brave's `adblock-rust` engine.
pub fn should_block(url: &str, source_url: &str, resource_type: &str) -> bool {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return false;
    }
    let src = if source_url.starts_with("http://") || source_url.starts_with("https://") {
        source_url
    } else {
        url
    };
    let Ok(req) = Request::new(url, src, resource_type, "get") else {
        return false;
    };
    let Ok(guard) = get_engine().read() else {
        return false;
    };
    guard.check_network_request(&req).should_block()
}

/// Site-specific cosmetic CSS rules from Brave's `adblock-rust` engine.
pub fn cosmetic_css(page_url: &str) -> Option<String> {
    if !(page_url.starts_with("http://") || page_url.starts_with("https://")) {
        return None;
    }
    let guard = get_engine().read().ok()?;
    let res = guard.url_cosmetic_resources(page_url);
    if res.hide_selectors.is_empty() {
        return None;
    }
    let selectors: Vec<&str> = res.hide_selectors.iter().map(String::as_str).collect();
    Some(format!("{}{{display:none!important}}", selectors.join(",")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brave_engine_blocks_ads_and_trackers() {
        assert!(should_block(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/",
            "script"
        ));
        assert!(should_block(
            "https://ad.doubleclick.net/ddm/ad.js",
            "https://news.example.com/article",
            "script"
        ));
        assert!(should_block(
            "https://www.google-analytics.com/analytics.js",
            "https://example.com/",
            "script"
        ));
        assert!(should_block(
            "https://www.youtube.com/api/stats/ads?v=123",
            "https://www.youtube.com/watch?v=123",
            "xmlhttprequest"
        ));
        assert!(should_block(
            "https://cdn.example-ads.com/ads/banner-top.png",
            "https://mysite.org/",
            "image"
        ));
    }

    #[test]
    fn brave_engine_preserves_normal_sites_and_exceptions() {
        assert!(!should_block(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/",
            "document"
        ));
        assert!(!should_block(
            "https://accounts.google.com/v3/signin/identifier",
            "https://accounts.google.com/",
            "script"
        ));
        assert!(!should_block(
            "https://clients2.google.com/service/update2/crx?response=redirect&x=id%3Dabc",
            "https://chromewebstore.google.com/",
            "other"
        ));
        assert!(!should_block(
            "https://github.com/thelevi34/codex-auto-handover",
            "https://github.com/",
            "document"
        ));
        assert!(rule_count() > 3000);
    }

    #[test]
    fn brave_engine_cosmetic_rules() {
        let css = cosmetic_css("https://www.youtube.com/watch?v=123").unwrap_or_default();
        assert!(css.contains("#masthead-ad") || css.contains("ytd-ad-slot-renderer"));
    }
}
