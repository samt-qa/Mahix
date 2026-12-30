//! Decides how likely a candidate belongs to an app, and says why.
use crate::model::{App, Candidate, Confidence, Leftover, Reason, TargetKind};
use crate::normalize::{app_key, is_within, path_key, publisher_key};
use crate::protect::Protected;

pub const HIGH: i32 = 70;
pub const MEDIUM: i32 = 40;

/// Returns `None` when nothing links the candidate to the app.
/// `others` is every other installed app.
pub fn score(app: &App, others: &[App], c: &Candidate, protected: &Protected) -> Option<Leftover> {
    let mut reasons = Vec::new();
    let mut add = |weight: i32, text: String| reasons.push(Reason { weight, text });

    let key = app_key(&app.name);
    let cand = app_key(&c.name);
    let publisher = app
        .publisher
        .as_deref()
        .map(publisher_key)
        .unwrap_or_default();

    let name_match = !key.is_empty() && cand == key;
    let at_location = c.kind == TargetKind::Directory
        && app
            .install_location
            .as_deref()
            .is_some_and(|l| !path_key(l).is_empty() && path_key(l) == path_key(&c.path));

    if name_match {
        add(70, format!("name matches \"{}\"", app.name));
    }
    if at_location {
        add(50, "is the install folder the app registered".into());
    }
    if reasons.is_empty() {
        return None;
    }
    let mut add = |weight: i32, text: String| reasons.push(Reason { weight, text });
    if let Some(dir) = &c.publisher_dir {
        if !publisher.is_empty() && publisher_key(dir) == publisher {
            add(20, format!("inside publisher folder \"{dir}\""));
        } else {
            add(
                -40,
                format!("inside \"{dir}\", which is not this app's publisher"),
            );
        }
    }
    if name_match && key.chars().count() < 4 {
        add(-40, "name is too short to be distinctive".into());
    }

    let blocked = protected
        .blocks(c)
        .or_else(|| shared_with(c, &cand, others));
    let score = reasons.iter().map(|r| r.weight).sum();
    let confidence = match (&blocked, score) {
        (Some(_), _) => Confidence::Blocked,
        (None, s) if s >= HIGH => Confidence::High,
        (None, s) if s >= MEDIUM => Confidence::Medium,
        _ => Confidence::Low,
    };
    if let Some(text) = blocked {
        reasons.push(Reason {
            weight: 0,
            text: format!("blocked: {text}"),
        });
    }
    Some(Leftover {
        candidate: c.clone(),
        confidence,
        score,
        reasons,
    })
}

fn shared_with(c: &Candidate, cand_key: &str, others: &[App]) -> Option<String> {
    others.iter().find_map(|o| {
        if app_key(&o.name) == cand_key {
            return Some(format!("\"{}\" is installed and has the same name", o.name));
        }
        // A publisher's own folder usually holds data of all its apps.
        if o.publisher
            .as_deref()
            .is_some_and(|p| publisher_key(p) == publisher_key(&c.name))
        {
            return Some(format!("\"{}\" by the same publisher is installed", o.name));
        }
        let loc = o.install_location.as_deref()?;
        (c.kind == TargetKind::Directory
            && !path_key(loc).is_empty()
            && (is_within(loc, &c.path) || is_within(&c.path, loc)))
        .then(|| format!("\"{}\" is installed there", o.name))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, publisher: &str, loc: Option<&str>) -> App {
        App {
            name: name.into(),
            publisher: Some(publisher.into()),
            install_location: loc.map(Into::into),
            ..App::default()
        }
    }
    fn dir(path: &str, publisher: Option<&str>) -> Candidate {
        Candidate {
            kind: TargetKind::Directory,
            path: path.into(),
            name: path.rsplit('\\').next().unwrap().into(),
            publisher_dir: publisher.map(Into::into),
        }
    }
    fn level(a: &App, others: &[App], c: &Candidate) -> Option<Confidence> {
        score(a, others, c, &Protected::default()).map(|l| l.confidence)
    }

    #[test]
    fn levels() {
        let a = app("Foo Player 2.1", "Acme Inc.", Some(r"D:\Stuff"));
        let hit = |p, d| level(&a, &[], &dir(p, d));
        assert_eq!(hit(r"C:\PF\Foo Player", None), Some(Confidence::High));
        assert_eq!(
            hit(r"C:\PF\Acme\Foo Player", Some("Acme")),
            Some(Confidence::High)
        );
        assert_eq!(
            hit(r"C:\PF\Other\Foo Player", Some("Other")),
            Some(Confidence::Low)
        );
        // A generic registered folder may hold the user's own files.
        assert_eq!(hit(r"D:\Stuff", None), Some(Confidence::Medium));
        assert_eq!(hit(r"C:\PF\Foo", None), None);
    }

    #[test]
    fn short_names_are_never_high() {
        assert_eq!(
            level(&app("Go", "x", None), &[], &dir(r"C:\PF\Go", None)),
            Some(Confidence::Low)
        );
    }

    #[test]
    fn anything_shared_is_blocked() {
        let py = app("Python 3.12.1", "PSF", None);
        let c = dir(r"C:\PF\Python", None);
        assert_eq!(
            level(&py, &[app("Python 3.13.0", "PSF", None)], &c),
            Some(Confidence::Blocked)
        );
        let nested = [app("Plugin", "Z", Some(r"C:\PF\Python\plugin"))];
        assert_eq!(level(&py, &nested, &c), Some(Confidence::Blocked));
        let acme = app("Acme", "Acme", None);
        let sibling = [app("Other Tool", "Acme Inc", None)];
        assert_eq!(
            level(&acme, &sibling, &dir(r"C:\PF\Acme", None)),
            Some(Confidence::Blocked)
        );
    }
}
