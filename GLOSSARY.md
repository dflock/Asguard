# Asguard

Asguard is a static site generator that treats the AsciiDoc document model as the site model. These terms describe the content it reads and the site it builds.

## Sources

**Site Directory**:
The folder that holds `site.toml`, usually a repository's root. Includes can read any file inside it and nothing outside it.
_Avoid_: Project root, site root (ambiguous with the content folder)

**Content Folder**:
The folder inside the Site Directory whose files become Pages, Partials, Site Files and Static Files. `content` unless `site.toml` names another.
_Avoid_: Source folder, content root

**Page**:
An AsciiDoc source file that produces an output URL.
_Avoid_: Post, article, document (when meaning the file)

**Partial**:
An include-only source file that produces no URL of its own, marked by a `_` prefix or by living in a Partial folder (`partials/`, or the folders the site names). A Page's private docinfo is a Partial too.
_Avoid_: Fragment, snippet, include

**Static File**:
A file published as-is at its own URL, never parsed or rendered. The Site Model knows its URL, so links to it can be checked.
_Avoid_: Asset (reserved for theme files), raw page

**Site File**:
A source file written in AsciiDoc that configures the site instead of being published, such as `nav.adoc` or `_attributes.adoc`.
_Avoid_: Config page, special page

**Document**:
The parsed form of one source file, as the parser produces it.
_Avoid_: AST (in conversation), page (when meaning the parse result)

**Alias**:
A former source path or URL that a Page claims, so old links and xrefs still reach it. An Alias belongs to a Page and is not a Page itself.
_Avoid_: Redirect (the redirect is what an Alias produces)

**Redirect Rule**:
A site-level instruction that sends requests for a URL, or every URL under a prefix, elsewhere or reports them gone. It is not tied to any Page.
_Avoid_: Alias (an Alias always belongs to a Page)

**Draft**:
A Page that is indexed in every build but published only when building with the draft Profile. Published Pages may not link to it.
_Avoid_: Status, unpublished

**Unlisted**:
A Page that is built and reachable by URL, but left out of listings, feeds and navigation.
_Avoid_: Hidden

## Organisation

**Collection**:
A set of Pages that share a URL pattern, an ordering, a feed and archives, such as the blog.
_Avoid_: Section (an AsciiDoc heading), content type

**Taxonomy**:
A way of classifying Pages that generates a listing page for each value, such as tags or categories.
_Avoid_: Classification, facet

**Category**:
A Taxonomy with at most one value per Page, for Pages in a Collection. By default the value is the Page's subfolder inside its Collection.
_Avoid_: Folder (the folder is only the default source of the value)

**Listing**:
A generated page that lists Pages rather than presenting one, such as a Collection's index, an archive or a Taxonomy value's page. A Listing can be split across several numbered pages.
_Avoid_: Index page, archive (an archive is one kind of Listing)

**Feed**:
A syndication document for one Listing, such as the whole blog or one Category, published in one or more formats.
_Avoid_: RSS (one format among several)

**Tag**:
A Taxonomy with any number of values per Page. Two Tags are the same when their slugs are equal, whatever their spelling.
_Avoid_: Keyword (`:keywords:` is only the fallback source of tags)

**Series**:
An ordered set of Pages that share a series name, read one after another.
_Avoid_: Sequence, multi-part post

**Related Pages**:
The other published Pages in the same Collection that share the most Tags with a given Page.
_Avoid_: Related posts, similar pages

## Presentation

**Layout**:
The template that wraps a Page's HTML to make a whole web page. A Page names its Layout, or gets the default one.
_Avoid_: Template (a Layout is one kind of template), page template

**Theme**:
A folder of Layouts, other templates and Assets that a site uses for its look. The site's own templates take precedence over the Theme's.
_Avoid_: Skin, style

**Asset**:
A file that belongs to a Theme, such as a stylesheet or icon, copied into the site as it is.
_Avoid_: Static File (which comes from the Content Folder)

## Site

**Profile**:
A named set of attributes and site setting overrides chosen for one build, such as `draft` or `publish`. Several can be combined.
_Avoid_: Environment, target, mode (`env` is an AsciiDoc attribute)

**Site Model**:
The site-wide record of every Page's metadata, anchors, references and relationships, built before any HTML is written.
_Avoid_: Registry (acdc's extension registry), index, site index, link graph

**Word Count**:
The number of words a reader reads on a published Page: its prose, lists, tables, quotes, titles and captions, after includes and conditionals, excluding code blocks, literal text, passthroughs, comments and metadata. Code inside a sentence counts.
_Avoid_: Length, size

**Output Folder**:
The folder the build writes the site into.
_Avoid_: Build folder, public folder, dist

**Indexing**:
The build stage that reads every Document and builds the Site Model.
_Avoid_: Index pass (when it would be confused with the Term Index)

**Term Index**:
The generated A–Z page listing where index terms occur across the site.
_Avoid_: Index (unqualified)
