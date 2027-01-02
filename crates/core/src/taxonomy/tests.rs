use std::path::PathBuf;

use super::{index, slugify, split_tags};
use crate::{meta::PageMeta, site::Page};

/// Every Tag and Category string on the author's site, Drafts included,
/// with the slug Pelican gave it. The slugs come from Pelican's own
/// `slugify` (`spike/pelican-slugify/expected.tsv`); `technology`, `google`,
/// `microsoft` and `chromeos` are newer than that list and are their own
/// slugs. `posts` is the Category Pelican gave the Drafts directly in
/// `posts/`. A change here changes a published URL (S3, #21).
const SITE: &[(&str, &str)] = &[
    ("alac", "alac"),
    ("Andrew Gallant", "andrew-gallant"),
    ("animal welfare", "animal-welfare"),
    ("Anthony Fu", "anthony-fu"),
    ("apache", "apache"),
    ("apt", "apt"),
    ("asciidoc", "asciidoc"),
    ("asciidoctor", "asciidoctor"),
    ("audio", "audio"),
    ("aws", "aws"),
    ("backend", "backend"),
    ("bash", "bash"),
    ("blog", "blog"),
    ("books", "books"),
    ("bots", "bots"),
    ("british columbia", "british-columbia"),
    ("btrfs", "btrfs"),
    ("build", "build"),
    ("camping", "camping"),
    ("canada", "canada"),
    ("car free", "car-free"),
    ("centos", "centos"),
    ("chromeos", "chromeos"),
    ("coding", "coding"),
    ("colitis", "colitis"),
    ("Commodore Ballroom", "commodore-ballroom"),
    ("compositing", "compositing"),
    ("compression", "compression"),
    ("compton", "compton"),
    ("computing", "computing"),
    ("config", "config"),
    ("consumption", "consumption"),
    ("convert", "convert"),
    ("copyright", "copyright"),
    ("cron", "cron"),
    ("css", "css"),
    ("David Peter", "david-peter"),
    ("debian", "debian"),
    ("design", "design"),
    ("development", "development"),
    ("diet", "diet"),
    ("dillo", "dillo"),
    ("disruption", "disruption"),
    ("drawing", "drawing"),
    ("dreamhost", "dreamhost"),
    ("economics", "economics"),
    ("environment", "environment"),
    ("family", "family"),
    ("farming", "farming"),
    ("fat32", "fat32"),
    ("fermentation", "fermentation"),
    ("filesystems", "filesystems"),
    ("finance", "finance"),
    ("flac", "flac"),
    ("Florence + the Machine", "florence-the-machine"),
    ("fodmap", "fodmap"),
    ("food", "food"),
    ("foss", "foss"),
    ("frontend", "frontend"),
    ("funding", "funding"),
    ("games", "games"),
    ("gardening", "gardening"),
    ("gemini", "gemini"),
    ("gemtext", "gemtext"),
    ("gig", "gig"),
    ("git", "git"),
    ("Gogol Bordello", "gogol-bordello"),
    ("google", "google"),
    ("government", "government"),
    ("gratitude", "gratitude"),
    ("green", "green"),
    ("health", "health"),
    ("history", "history"),
    ("home & garden", "home-garden"),
    ("hosting", "hosting"),
    ("howto", "howto"),
    ("imagemagick", "imagemagick"),
    ("images", "images"),
    ("inkscape", "inkscape"),
    ("javascript", "javascript"),
    ("jinja", "jinja"),
    ("jpeg", "jpeg"),
    ("kayaking", "kayaking"),
    ("keto", "keto"),
    ("Kraftwerk", "kraftwerk"),
    ("labstr", "labstr"),
    ("life", "life"),
    ("linux", "linux"),
    ("lxde", "lxde"),
    ("makers", "makers"),
    ("meditation", "meditation"),
    ("microsoft", "microsoft"),
    ("Morcheeba", "morcheeba"),
    ("music", "music"),
    ("my-pelican-plugins", "my-pelican-plugins"),
    ("Neil Gaiman", "neil-gaiman"),
    ("Nick Cave & Warren Ellis", "nick-cave-warren-ellis"),
    ("ninja", "ninja"),
    ("opendata", "opendata"),
    ("opensource", "opensource"),
    ("optimization", "optimization"),
    ("Orpheum Theatre", "orpheum-theatre"),
    ("patents", "patents"),
    ("Paweł Kuna", "pawel-kuna"),
    ("pdf", "pdf"),
    ("pelican", "pelican"),
    ("personal", "personal"),
    ("plugin", "plugin"),
    ("png", "png"),
    ("politics", "politics"),
    ("posts", "posts"),
    ("powershell", "powershell"),
    ("python", "python"),
    ("Queen Elizabeth Theatre", "queen-elizabeth-theatre"),
    ("rant", "rant"),
    ("read aloud", "read-aloud"),
    ("recipe", "recipe"),
    ("reddit", "reddit"),
    ("religion", "religion"),
    ("research", "research"),
    ("retro", "retro"),
    ("review", "review"),
    ("Rogers Arena", "rogers-arena"),
    ("s3", "s3"),
    ("scd", "scd"),
    ("science", "science"),
    ("scraping", "scraping"),
    ("scrapy", "scrapy"),
    ("seo", "seo"),
    ("Sigur Rós", "sigur-ros"),
    ("siteguide", "siteguide"),
    ("skiing", "skiing"),
    ("software", "software"),
    ("software-development", "software-development"),
    ("sonos", "sonos"),
    ("space", "space"),
    (
        "speedrunning-computer-games-history",
        "speedrunning-computer-games-history",
    ),
    ("stack overflow", "stack-overflow"),
    ("startups", "startups"),
    ("statistics", "statistics"),
    ("stats", "stats"),
    ("sunshine coast", "sunshine-coast"),
    ("svg", "svg"),
    ("sysadmin", "sysadmin"),
    ("tech", "tech"),
    ("technology", "technology"),
    ("telephony", "telephony"),
    ("The Commodore Ballroom", "the-commodore-ballroom"),
    ("things", "things"),
    ("thunar", "thunar"),
    ("til", "til"),
    ("transparency", "transparency"),
    ("travel", "travel"),
    ("tutorial", "tutorial"),
    ("udf", "udf"),
    ("uk", "uk"),
    ("unix", "unix"),
    ("vancouver", "vancouver"),
    ("virtualbox", "virtualbox"),
    ("virtualenv", "virtualenv"),
    ("vite", "vite"),
    ("voip", "voip"),
    ("vscode", "vscode"),
    ("vuejs", "vuejs"),
    ("web", "web"),
    ("windows", "windows"),
    ("work", "work"),
    ("writing", "writing"),
    ("wtf", "wtf"),
    ("xfce", "xfce"),
    ("xubuntu", "xubuntu"),
    ("Zachary Yedidia", "zachary-yedidia"),
];

#[test]
fn every_site_value_keeps_its_pelican_slug() {
    let wrong: Vec<String> = SITE
        .iter()
        .filter(|(value, slug)| slugify(value) != *slug)
        .map(|(value, slug)| format!("{value}: {} (Pelican: {slug})", slugify(value)))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(SITE.len(), 172);
}

#[test]
fn character_references_are_decoded_first() {
    assert_eq!(slugify("Ben &amp; Jerry"), "ben-jerry");
    assert_eq!(slugify("it&#8217;s"), "it-s");
    assert_eq!(slugify("Node.js"), "node-js");
    assert_eq!(slugify("!!!"), "");
}

#[test]
fn tags_split_on_semicolons_if_there_are_any() {
    assert_eq!(split_tags("a, b ,, c"), ["a", "b", "c"]);
    assert_eq!(
        split_tags("Nick Cave & Warren Ellis; a, b;"),
        ["Nick Cave & Warren Ellis", "a, b"]
    );
}

fn page(source: &str, tags: &[&str], category: Option<&str>) -> Page {
    let mut meta = PageMeta::default();
    meta.written_tags = tags.iter().map(|&tag| tag.to_owned()).collect();
    meta.tags = meta.written_tags.clone();
    meta.tag_slugs = tags.iter().map(|tag| slugify(tag)).collect();
    meta.written_category = category.map(str::to_owned);
    meta.category = meta.written_category.clone();
    meta.category_slug = category.map(slugify);
    Page {
        source: PathBuf::from(source),
        meta,
        ..Page::default()
    }
}

#[test]
fn a_term_is_named_by_its_most_common_spelling() {
    let mut pages = vec![
        page("a.adoc", &["Rust", "web"], Some("Tech")),
        page("b.adoc", &["rust"], Some("tech")),
        page("c.adoc", &["rust", "Web"], Some("tech")),
        page("d.adoc", &["WEB"], None),
    ];
    let (tags, categories, spellings) = index(&mut pages);
    assert_eq!(tags["rust"].name, "rust");
    assert_eq!(
        tags["rust"].pages,
        [
            PathBuf::from("a.adoc"),
            PathBuf::from("b.adoc"),
            PathBuf::from("c.adoc")
        ]
    );
    // Each `web` spelling is used once, so the first used wins.
    assert_eq!(tags["web"].name, "web");
    assert_eq!(categories["tech"].name, "tech");
    // Pages see the display names, in the order they wrote them.
    assert_eq!(pages[0].meta.tags, ["rust", "web"]);
    assert_eq!(pages[0].meta.written_tags, ["Rust", "web"]);
    assert_eq!(pages[0].meta.category.as_deref(), Some("tech"));
    let warned: Vec<(usize, &str, &str)> = spellings
        .iter()
        .map(|s| (s.page, s.entry, s.diagnostic.message.as_str()))
        .collect();
    assert_eq!(
        warned,
        [
            (
                0,
                "keywords",
                "the Tag `Rust` is shown as `rust`, its most common spelling"
            ),
            (
                0,
                "page-category",
                "the Category `Tech` is shown as `tech`, its most common spelling"
            ),
            (
                2,
                "keywords",
                "the Tag `Web` is shown as `web`, its most common spelling"
            ),
            (
                3,
                "keywords",
                "the Tag `WEB` is shown as `web`, its most common spelling"
            ),
        ]
    );
}
