//! Whether a newer Ngó Sen for macOS is out, read from GitHub's list of releases. Every release so
//! far is marked as a pre-release, so the address of the latest one answers nothing.

use ngosen_settings::json::Json;
use ngosen_settings::update::{Version, newer, parse, text};

/// Asked at most this often, in seconds, counted from the last answer.
const EVERY: u64 = 24 * 60 * 60;

/// The list of releases, newest first.
pub const LIST: &str = "https://api.github.com/repos/ngosen/macngosen/releases?per_page=30";

/// The newest release that can be downloaded: no draft, and its disk image is still there (one
/// withdrawn keeps its page). None when `list` is not a list of releases; `Some(None)` when it is
/// and offers nothing.
pub fn newest(list: &str) -> Option<Option<Version>> {
    let Json::List(all) = Json::read(list)? else { return None };
    let version = |release: &Json| {
        let version = parse(release.get("tag_name")?.scalar()?.strip_prefix('v')?)?;
        let image = format!("NgoSen-{}.dmg", text(version));
        let Some(Json::List(assets)) = release.get("assets") else { return None };
        let there = assets.iter().any(|a| a.get("name").and_then(Json::scalar) == Some(image.as_str()));
        (matches!(release.get("draft"), Some(Json::Bool(false))) && there).then_some(version)
    };
    all.iter().all(|r| r.get("tag_name").is_some()).then(|| all.iter().filter_map(version).max())
}

/// The version to offer while `running` runs, from what was stored: anyone can write there.
pub fn offered(latest: &str, running: &str) -> Option<String> {
    newer(latest, running).map(text)
}

/// The page of a release, built from its numbers alone.
pub fn page(version: &str) -> Option<String> {
    parse(version).map(|v| format!("https://github.com/ngosen/macngosen/releases/tag/v{}", text(v)))
}

/// Whether to ask again; `last` is when the last answer came, 0 for never. A time ahead of `now`
/// means the clock was set back.
pub fn due(now: u64, last: u64) -> bool {
    last > now || now - last >= EVERY
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, draft: bool, assets: &[&str]) -> String {
        let assets: Vec<String> = assets.iter().map(|a| format!("{{\"name\":\"{a}\",\"size\":1}}")).collect();
        format!("{{\"tag_name\":\"{tag}\",\"draft\":{draft},\"prerelease\":true,\"assets\":[{}]}}", assets.join(","))
    }

    fn list(all: &[String]) -> Option<Option<String>> {
        newest(&format!("[{}]", all.join(","))).map(|v| v.map(text))
    }

    #[test]
    fn the_newest_release_with_its_disk_image_is_offered() {
        let found = |v: &str| Some(Some(v.to_string()));
        let (old, new) = (release("v0.1.9", false, &["NgoSen-0.1.9.dmg"]), release("v0.1.14", false, &["x.txt", "NgoSen-0.1.14.dmg"]));
        assert_eq!(list(&[old.clone(), new.clone()]), found("0.1.14"));
        // Withdrawn, a draft, another project's tag, the image of another version.
        for other in [
            release("v0.1.15", false, &[]),
            release("v0.1.15", true, &["NgoSen-0.1.15.dmg"]),
            release("0.1.15", false, &["NgoSen-0.1.15.dmg"]),
            release("v0.1.15-rc1", false, &["NgoSen-0.1.15-rc1.dmg"]),
            release("v0.1.15", false, &["NgoSen-0.1.14.dmg"]),
        ] {
            assert_eq!(list(&[other.clone(), new.clone()]), found("0.1.14"), "{other}");
            assert_eq!(list(&[other]), Some(None));
        }
        assert_eq!(list(&[]), Some(None));
    }

    #[test]
    fn an_answer_that_is_no_list_of_releases_says_nothing() {
        for bad in ["", "<html>", "{\"message\":\"API rate limit exceeded\"}", "[{\"tag_name\":\"v0.1.14\"", "[1]"] {
            assert_eq!(newest(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_a_newer_version_is_offered_and_its_page_is_built_from_the_numbers() {
        assert_eq!(offered("0.1.16", "0.1.15").as_deref(), Some("0.1.16"));
        for latest in ["0.1.15", "0.1.9", "", "0.1.16/../x"] {
            assert_eq!(offered(latest, "0.1.15"), None, "{latest}");
        }
        assert_eq!(page("0.1.16").as_deref(), Some("https://github.com/ngosen/macngosen/releases/tag/v0.1.16"));
        assert_eq!(page("0.1.16?x"), None);
    }

    #[test]
    fn asked_once_a_day() {
        assert!(due(1_000_000, 0) && due(1_000_000, 1_000_000 - EVERY) && due(1_000_000, 1_000_001));
        assert!(!due(1_000_000, 1_000_001 - EVERY));
    }
}
