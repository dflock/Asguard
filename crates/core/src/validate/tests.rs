use super::resolve;

#[test]
fn paths_resolve_against_the_page_url_as_a_browser_does() {
    assert_eq!(
        resolve("/posts/tech/foo/", "diagram.png"),
        "/posts/tech/foo/diagram.png"
    );
    assert_eq!(
        resolve("/posts/tech/foo.html", "diagram.png"),
        "/posts/tech/diagram.png"
    );
    assert_eq!(resolve("/posts/tech/foo/", "../bar/"), "/posts/tech/bar/");
    assert_eq!(
        resolve("/posts/tech/foo/", "/images/x.png"),
        "/images/x.png"
    );
    assert_eq!(resolve("/", "a/./b/../c.png"), "/a/c.png");
    assert_eq!(resolve("/a/", "../../../x"), "/x");
    assert_eq!(resolve("/a/b", ".."), "/");
    assert_eq!(resolve("/a/b/c", "."), "/a/b/");
}
