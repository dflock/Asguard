use super::{FailureLevel, Severity, byte_offset, find_include};

#[test]
fn find_include_matches_written_and_substituted_targets() {
    let text = "= P\n\n  include::partials/a.adoc[]\ninclude::{dir}/b.adoc[leveloffset=+1]\n\\include::c.adoc[]\n";
    assert_eq!(find_include(text, "partials/a.adoc"), Some((3, 3)));
    assert_eq!(find_include(text, "partials/b.adoc"), Some((4, 1)));
    assert_eq!(find_include(text, "c.adoc"), None, "escaped directive");
    assert_eq!(find_include(text, "other.adoc"), None);
}

#[test]
fn byte_offsets_count_characters() {
    let text = "ab\nçd {x}\n";
    assert_eq!(byte_offset(text, 1, 1), Some(0));
    assert_eq!(byte_offset(text, 2, 1), Some(3));
    assert_eq!(byte_offset(text, 2, 4), Some(7), "ç is two bytes");
    assert_eq!(byte_offset(text, 9, 1), None);
}

#[test]
fn failure_levels() {
    use FailureLevel::{Error, None, Warn};
    assert!(Error.fails_on(Severity::Error) && !Error.fails_on(Severity::Warning));
    assert!(Warn.fails_on(Severity::Warning) && !Warn.fails_on(Severity::Info));
    assert!(!None.fails_on(Severity::Error));
    assert_eq!("warning".parse::<FailureLevel>(), Ok(Warn));
    assert!("fatal".parse::<FailureLevel>().is_err());
}
